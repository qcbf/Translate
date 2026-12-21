//! A real edit control receives the first keystrokes while Edge starts.
//! Once someone starts typing, leave selection, paste and IME composition to Windows.
use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            Controls::{EM_SETLIMITTEXT, EM_SETSEL},
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::SetFocus,
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, Result, w},
};

pub const SUBMIT: usize = 6;

pub struct Launch {
    window: HWND,
    pub input: HWND,
    button: HWND,
    hint: HWND,
    font: Cell<HFONT>,
    pub active: Cell<bool>,
}

impl Launch {
    pub fn create(window: HWND) -> Result<Self> {
        let child = |class, text, style, id| unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                text,
                WS_CHILD | style,
                0,
                0,
                0,
                0,
                Some(window),
                Some(HMENU(id as *mut _)),
                None,
                None,
            )
        };
        let input = child(
            w!("EDIT"),
            w!(""),
            WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0,
        )?;
        let button = child(w!("BUTTON"), w!("查询"), WINDOW_STYLE::default(), SUBMIT)?;
        let hint = child(w!("STATIC"), w!(""), WINDOW_STYLE::default(), 0)?;
        unsafe {
            SendMessageW(input, EM_SETLIMITTEXT, Some(WPARAM(5000)), None);
        }
        let launch = Self {
            window,
            input,
            button,
            hint,
            active: Cell::new(true),
            font: Cell::default(),
        };
        launch.scale_font();
        launch.layout();
        launch.visible(true);
        Ok(launch)
    }

    pub fn scale_font(&self) {
        unsafe {
            let h = -((GetDpiForWindow(self.window) * 16 / 96) as i32);
            let font = CreateFontW(
                h,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Microsoft YaHei UI"),
            );
            for control in [self.input, self.button, self.hint] {
                SendMessageW(
                    control,
                    WM_SETFONT,
                    Some(WPARAM(font.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            let old = self.font.replace(font);
            if !old.is_invalid() {
                let _ = DeleteObject(old.into());
            }
        }
    }

    pub fn layout(&self) {
        unsafe {
            let mut rect = RECT::default();
            let _ = GetClientRect(self.window, &mut rect);
            let dpi = GetDpiForWindow(self.window) as i32;
            let px = |n| n * dpi / 96;
            let width = (rect.right - px(48)).min(px(540));
            let x = (rect.right - width) / 2;
            let y = rect.bottom / 3;
            let _ = MoveWindow(self.input, x, y, width - px(90), px(32), true);
            let _ = MoveWindow(self.button, x + width - px(80), y, px(80), px(32), true);
            let _ = MoveWindow(self.hint, x, y + px(48), width, px(96), true);
        }
    }

    pub fn visible(&self, show: bool) {
        self.active.set(show);
        if show {
            self.layout();
        }
        for control in [self.input, self.button, self.hint] {
            unsafe {
                let _ = ShowWindow(control, if show { SW_SHOWNA } else { SW_HIDE });
            }
        }
    }

    pub fn status(&self, message: &str) {
        unsafe {
            let _ = SetWindowTextW(self.hint, &HSTRING::from(message));
        }
    }

    pub fn focus(&self) {
        unsafe {
            let _ = SetFocus(Some(self.input));
            SendMessageW(self.input, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }

    pub fn text(&self) -> String {
        unsafe {
            let mut data = vec![0u16; GetWindowTextLengthW(self.input) as usize + 1];
            let len = GetWindowTextW(self.input, &mut data);
            String::from_utf16_lossy(&data[..len as usize])
        }
    }

    pub fn clear(&self) {
        unsafe {
            let _ = SetWindowTextW(self.input, w!(""));
        }
    }
}

impl Drop for Launch {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.font.get().into());
        }
    }
}
