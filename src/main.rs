#![windows_subsystem = "windows"]

mod browser;
mod launch;
mod tray;
mod window;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use windows::{
    Win32::{
        Foundation::*,
        System::Com::*,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, w},
};

use browser::Browser;
use launch::Launch;

const ACTIVATE: u32 = WM_APP + 2;
const DOCUMENT_READY: u32 = WM_APP + 3;
const BROWSER_FAILED: u32 = WM_APP + 4;
const HIDE: usize = 7;
const FOCUS: usize = 8;
const RETRY: usize = 9;
const LEFT: usize = 10;
const UP: usize = 11;
const RIGHT: usize = 12;
const DOWN: usize = 13;

// WebView2 callbacks and Windows messages run on this single apartment.
// Clone the handle before calling out to Win32, which can re-enter the window procedure.
thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

fn current() -> Option<Rc<App>> {
    APP.try_with(|slot| slot.borrow().clone()).ok().flatten()
}

struct App {
    hwnd: HWND,
    hotkey: Option<&'static str>,
    tray: tray::Tray,
    launch: Launch,
    movement: Cell<Option<window::Movement>>,
    browser: RefCell<Option<Rc<Browser>>>,
    starting: Cell<bool>,
    pending: RefCell<Option<String>>,
}

impl App {
    fn page(&self) -> Option<Rc<Browser>> {
        self.browser.borrow().clone()
    }

    fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() }
    }

    fn foreground(&self) -> bool {
        self.visible() && unsafe { GetForegroundWindow() == self.hwnd }
    }

    fn toggle(&self) {
        if self.foreground() {
            self.hide();
        } else {
            self.show();
        }
    }

    fn hide(&self) {
        self.stop_moving();
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        if let Some(view) = self.page() {
            view.suspend();
        }
    }

    fn show(&self) {
        unsafe {
            let mode = if IsIconic(self.hwnd).as_bool() {
                SW_RESTORE
            } else {
                SW_SHOW
            };
            let _ = ShowWindow(self.hwnd, mode);
            // The first ShowWindow can inherit SW_HIDE from the launcher's STARTUPINFO.
            if !self.visible() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.hwnd);
        }
        if self.launch.active.get() {
            self.launch.focus();
        }
        self.open_browser();
    }

    fn open_browser(&self) {
        if let Some(view) = self.page() {
            view.resume();
            if !self.launch.active.get() {
                view.show();
                self.focus();
            }
            let target = self.pending.take();
            if let Some(url) = target
                && let Err(err) = view.navigate(&url)
            {
                self.browser_error(err.code().0 as u32);
            }
        } else if !self.starting.replace(true) {
            self.launch
                .status("正在加载有道词典，输入后按 Enter 即可查询");
            if let Err(err) = Browser::begin(self.hwnd) {
                self.browser_error(err.code().0 as u32);
            }
        }
    }

    fn browser_ready(&self, browser: Rc<Browser>) {
        self.starting.set(false);
        self.browser.replace(Some(browser.clone()));
        if self.visible() {
            self.open_browser();
        } else {
            browser.suspend();
        }
    }

    fn browser_error(&self, code: u32) {
        self.starting.set(false);
        drop(self.browser.take());
        self.pending.replace(Some(browser::HOME.into()));
        self.launch.visible(true);
        self.launch.status(&format!(
            "WebView2 加载失败（0x{code:08X}）。请检查运行时，按 F5 重试。"
        ));
        if self.foreground() {
            self.launch.focus();
        }
    }

    fn submit(&self) {
        let url = browser::lookup_url(&self.launch.text());
        self.pending.replace(Some(url));
        self.launch.clear();
        self.launch.status("正在查询…");
        self.open_browser();
    }

    fn document_ready(&self) {
        let Some(view) = self.page() else { return };
        if self.launch.active.get() {
            // Do not replace a partially typed query when the homepage finishes loading.
            if !self.launch.text().is_empty() {
                self.launch
                    .status("按 Enter 查询，或清空后按 Enter 打开首页");
                return;
            }
            self.launch.visible(false);
        }
        if self.visible() {
            view.show();
            self.focus();
        }
    }

    fn focus(&self) {
        if !self.foreground() {
            return;
        }
        if self.launch.active.get() {
            self.launch.focus();
        } else if let Some(view) = self.page() {
            view.focus();
        }
    }

    fn command(&self, id: usize) {
        match id {
            tray::TOGGLE => {
                if self.visible() {
                    self.hide();
                } else {
                    self.show();
                }
            }
            tray::HOME => {
                self.launch.clear();
                self.pending.replace(Some(browser::HOME.into()));
                self.show();
            }
            tray::STARTUP => {
                if let Err(err) = tray::toggle_startup() {
                    self.message(&format!("无法修改开机自启设置。\n{err}"));
                }
            }
            tray::HELP => {
                let hotkey = self.hotkey.unwrap_or("注册失败，请检查快捷键冲突");
                self.message(&format!("显示 / 隐藏　{hotkey}\n隐藏到托盘　Esc\n移动窗口　　Alt + 方向键（长按加速）\n选中搜索框　Ctrl + L\n刷新 / 重试　F5"));
            }
            tray::EXIT => unsafe {
                let _ = DestroyWindow(self.hwnd);
            },
            launch::SUBMIT | RETRY if self.launch.active.get() => self.submit(),
            HIDE => self.hide(),
            FOCUS => self.focus(),
            LEFT | UP | RIGHT | DOWN => self.start_moving(id),
            _ => {}
        }
    }

    fn message(&self, text: &str) {
        unsafe {
            MessageBoxW(
                Some(self.hwnd),
                &HSTRING::from(text),
                w!("Translate"),
                MB_OK | MB_ICONINFORMATION,
            );
        }
    }
}

// Native and WebView2 key messages both use bit 30 for auto-repeat.
// Consume repeats so they neither restart the timer nor navigate the page.
fn move_repeat(command: usize, flags: i32) -> bool {
    matches!(command, LEFT | UP | RIGHT | DOWN) && flags & (1 << 30) != 0
}

fn shortcut(key: u32) -> Option<usize> {
    let held = |vk: VIRTUAL_KEY| unsafe { GetKeyState(vk.0.into()) < 0 };
    match VIRTUAL_KEY(key as u16) {
        VK_ESCAPE => Some(HIDE),
        VK_F1 => Some(tray::HELP),
        VK_L if held(VK_CONTROL) => Some(FOCUS),
        VK_LEFT if held(VK_MENU) => Some(LEFT),
        VK_UP if held(VK_MENU) => Some(UP),
        VK_RIGHT if held(VK_MENU) => Some(RIGHT),
        VK_DOWN if held(VK_MENU) => Some(DOWN),
        _ => None,
    }
}

fn run() -> Result<()> {
    let hidden = std::env::args_os().any(|arg| arg == tray::START_HIDDEN);
    if window::activate_existing(hidden) {
        return Ok(());
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let result = window::run(hidden);
    APP.replace(None);
    unsafe {
        CoUninitialize();
    }
    result
}

fn main() {
    if let Err(err) = run() {
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(err.to_string()),
                w!("Translate 启动失败"),
                MB_ICONERROR,
            );
        }
    }
}
