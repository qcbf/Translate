use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Graphics::Gdi::{COLOR_WINDOW, GetSysColorBrush, MONITOR_DEFAULTTONULL, MonitorFromRect},
        System::LibraryLoader::GetModuleHandleW,
    },
    core::{Error, PCWSTR},
};

use super::*;

const CLASS: PCWSTR = w!("Translate.Youdao.Native");
const HOTKEY: i32 = 1;
const FORWARD_FOCUS: u32 = WM_APP + 5;
const MOVE_TIMER: usize = 1;
const TAP_STEP: i32 = 28;

#[derive(Clone, Copy)]
pub struct Movement {
    arrow: VIRTUAL_KEY,
    started: Instant,
    distance: i32,
}

// Integrate the speed in logical pixels, so uneven timer ticks don't change the pace.
fn hold_distance(elapsed: Duration) -> i32 {
    const START_SPEED: f64 = 480.0;
    const MAX_SPEED: f64 = 1800.0;
    const RAMP_SECONDS: f64 = 1.2;
    const ACCELERATION: f64 = (MAX_SPEED - START_SPEED) / RAMP_SECONDS;
    let seconds = elapsed
        .saturating_sub(Duration::from_millis(180))
        .as_secs_f64();
    let ramp = seconds.min(RAMP_SECONDS);
    let distance =
        START_SPEED * ramp + 0.5 * ACCELERATION * ramp * ramp + MAX_SPEED * (seconds - ramp);
    distance.round() as i32
}

pub fn activate_existing(hidden: bool) -> bool {
    unsafe {
        let Ok(hwnd) = FindWindowW(CLASS, None) else {
            return false;
        };
        if !hidden {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            let _ = PostMessageW(Some(hwnd), ACTIVATE, WPARAM(0), LPARAM(0));
        }
        true
    }
}

pub fn create(hidden: bool) -> Result<Rc<App>> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        // MAKEINTRESOURCEW(1), the icon ID embedded by winresource.
        let icon = LoadIconW(Some(instance), PCWSTR(std::ptr::without_provenance(1)))?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hIcon: icon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(Error::from_thread());
        }

        let dpi = GetDpiForSystem() as i32;
        let width = 620 * dpi / 96;
        let height = 520 * dpi / 96;
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            w!("Translate"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let launch = Launch::create(hwnd)?;
        let hotkey = [(MOD_WIN, "Ctrl+Shift+Win+T"), (MOD_ALT, "Ctrl+Shift+Alt+T")]
            .into_iter()
            .find_map(|(modifier, name)| {
                RegisterHotKey(
                    Some(hwnd),
                    HOTKEY,
                    modifier | MOD_SHIFT | MOD_CONTROL | MOD_NOREPEAT,
                    VK_T.0.into(),
                )
                .ok()
                .map(|_| name)
            });
        let tray = tray::Tray::new(hwnd, icon, hotkey);
        let installed = tray.install();
        let app = Rc::new(App {
            hwnd,
            hotkey,
            tray,
            launch,
            movement: Cell::new(None),
            browser: RefCell::default(),
            starting: Cell::new(false),
            pending: RefCell::new(Some(browser::HOME.into())),
        });
        APP.set(Some(app.clone()));
        if !hidden || !installed {
            app.show();
        }
        Ok(app)
    }
}

pub fn run(hidden: bool) -> Result<()> {
    let app = create(hidden)?;
    let hwnd = app.hwnd;
    unsafe {
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                -1 => return Err(Error::from_thread()),
                0 => return Ok(()),
                _ => {}
            }
            if matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN)
                && (msg.hwnd == hwnd
                    || app.launch.active.get() && IsChild(hwnd, msg.hwnd).as_bool())
            {
                let key = msg.wParam.0 as u32;
                let command = match VIRTUAL_KEY(key as u16) {
                    VK_RETURN if app.launch.active.get() => Some(launch::SUBMIT),
                    VK_F5 if app.launch.active.get() => Some(RETRY),
                    _ => shortcut(key),
                };
                if let Some(id) = command {
                    if !move_repeat(id, msg.lParam.0 as i32) {
                        app.command(id);
                    }
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

impl App {
    pub fn start_moving(&self, direction: usize) {
        self.stop_moving();
        if !self.foreground() || unsafe { IsZoomed(self.hwnd).as_bool() } {
            return;
        }
        let arrow = match direction {
            LEFT => VK_LEFT,
            UP => VK_UP,
            RIGHT => VK_RIGHT,
            DOWN => VK_DOWN,
            _ => return,
        };
        let started = Instant::now();
        if unsafe { SetTimer(Some(self.hwnd), MOVE_TIMER, 15, None) } != 0 {
            self.movement.set(Some(Movement {
                arrow,
                started,
                distance: 0,
            }));
        }
        if !nudge(self.hwnd, arrow, TAP_STEP) {
            self.stop_moving();
        }
    }

    pub fn stop_moving(&self) {
        if self.movement.take().is_some() {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), MOVE_TIMER);
            }
        }
    }

    fn move_tick(&self) {
        let Some(mut movement) = self.movement.get() else {
            return;
        };
        // A key-up may go to a different child when the search box hands focus to WebView2.
        let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(key.0.into()) < 0 };
        if !self.foreground()
            || !held(VK_MENU)
            || !held(movement.arrow)
            || unsafe { IsZoomed(self.hwnd).as_bool() }
        {
            self.stop_moving();
            return;
        }
        let distance = hold_distance(movement.started.elapsed());
        // Discard excess catch-up after a stalled UI frame.
        let step = (distance - movement.distance).min(90);
        if step > 0 {
            movement.distance = distance;
            self.movement.set(Some(movement));
            if !nudge(self.hwnd, movement.arrow, step) {
                self.stop_moving();
            }
        }
    }
}

fn nudge(hwnd: HWND, arrow: VIRTUAL_KEY, amount: i32) -> bool {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() {
            return false;
        }
        let dpi = GetDpiForWindow(hwnd) as i32;
        let px = |value| (value * dpi + 48) / 96;
        let step = px(amount);
        let (dx, dy) = match arrow {
            VK_LEFT => (-step, 0),
            VK_UP => (0, -step),
            VK_RIGHT => (step, 0),
            VK_DOWN => (0, step),
            _ => return false,
        };
        // Keep a draggable part of the caption on a monitor, including across displays.
        let caption_visible = |x, y| {
            let caption = RECT {
                left: r.left + x + px(72),
                right: r.right + x - px(180),
                top: r.top + y + px(20),
                bottom: r.top + y + px(20) + 1,
            };
            !MonitorFromRect(&caption, MONITOR_DEFAULTTONULL).is_invalid()
        };
        if !caption_visible(dx, dy) && caption_visible(0, 0) {
            return false;
        }
        SetWindowPos(
            hwnd,
            None,
            r.left + dx,
            r.top + dy,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .is_ok()
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(app) = current() else {
            return DefWindowProcW(hwnd, msg, wp, lp);
        };
        match msg {
            WM_HOTKEY if wp.0 == HOTKEY as usize => app.toggle(),
            WM_TIMER if wp.0 == MOVE_TIMER => app.move_tick(),
            WM_ACTIVATE if wp.0 & 0xffff == WA_INACTIVE as usize => {
                app.stop_moving();
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            ACTIVATE => app.show(),
            WM_SETFOCUS => {
                // Let activation finish before moving focus into the WebView child.
                let _ = PostMessageW(Some(hwnd), FORWARD_FOCUS, WPARAM(0), LPARAM(0));
            }
            FORWARD_FOCUS if GetFocus() == hwnd => app.focus(),
            DOCUMENT_READY => app.document_ready(),
            BROWSER_FAILED => app.browser_error(wp.0 as u32),
            WM_COMMAND => app.command(wp.0 & 0xffff),
            tray::TRAY_EVENT => match lp.0 as u32 {
                WM_LBUTTONDBLCLK => app.show(),
                WM_RBUTTONUP => {
                    if let Ok(id) = app.tray.popup() {
                        app.command(id);
                    }
                }
                _ => {}
            },
            WM_CLOSE => app.hide(),
            WM_SYSCOMMAND if wp.0 as u32 & 0xfff0 == SC_MINIMIZE => app.hide(),
            WM_SIZE if wp.0 == SIZE_MINIMIZED as usize => app.hide(),
            WM_SIZE => {
                if app.launch.active.get() {
                    app.launch.layout();
                }
                if let Some(view) = app.page() {
                    view.resize();
                }
            }
            WM_MOVE => {
                if let Some(view) = app.page() {
                    view.moved();
                }
            }
            WM_GETMINMAXINFO => {
                let info = &mut *(lp.0 as *mut MINMAXINFO);
                let dpi = GetDpiForWindow(hwnd) as i32;
                info.ptMinTrackSize = POINT {
                    x: 460 * dpi / 96,
                    y: 320 * dpi / 96,
                };
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                app.launch.scale_font();
            }
            WM_DESTROY => {
                app.stop_moving();
                if app.hotkey.is_some() {
                    let _ = UnregisterHotKey(Some(hwnd), HOTKEY);
                }
                drop(app.browser.take());
                PostQuitMessage(0);
            }
            _ if msg != 0 && msg == app.tray.taskbar_created => {
                app.tray.install();
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        LRESULT(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_has_a_tap_delay_then_accelerates_to_a_limit() {
        let at = |ms| hold_distance(Duration::from_millis(ms));
        assert_eq!(at(180), 0);
        let steps = (0..8)
            .map(|i| at(380 + 200 * i) - at(180 + 200 * i))
            .collect::<Vec<_>>();
        assert!(steps[..7].windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(&steps[6..], &[360, 360]);
    }

    #[test]
    fn only_repeated_move_keys_are_suppressed() {
        for direction in [LEFT, RIGHT, UP, DOWN] {
            assert!(!move_repeat(direction, 0x2000_0001));
            assert!(move_repeat(direction, 0x6000_0001));
        }
        assert!(!move_repeat(FOCUS, 0x4000_0001));
    }

    #[test]
    fn keeps_the_caption_reachable_on_the_desktop() -> Result<()> {
        unsafe {
            // A hidden window exercises the real monitor layout without taking focus.
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                None,
                WS_POPUP,
                40,
                40,
                620,
                520,
                None,
                None,
                None,
                None,
            )?;
            let moved = nudge(hwnd, VK_RIGHT, TAP_STEP);
            let beyond_desktop = GetSystemMetrics(SM_CYVIRTUALSCREEN) + 520;
            let crossed_edge = nudge(hwnd, VK_UP, beyond_desktop);
            DestroyWindow(hwnd)?;
            assert!(moved);
            assert!(!crossed_edge);
        }
        Ok(())
    }
}
