use std::{env, io, mem::size_of};
use windows::{
    Win32::{
        Foundation::{HWND, POINT},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, w},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

pub const START_HIDDEN: &str = "--autostart-minimized";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "Translate";

pub const TRAY_EVENT: u32 = WM_APP + 1;
pub const TOGGLE: usize = 1;
pub const STARTUP: usize = 2;
pub const HELP: usize = 3;
pub const EXIT: usize = 4;
pub const HOME: usize = 5;

pub struct Tray {
    data: NOTIFYICONDATAW,
    toggle_label: HSTRING,
    pub taskbar_created: u32,
}

impl Tray {
    pub fn new(hwnd: HWND, icon: HICON, hotkey: Option<&str>) -> Self {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY_EVENT,
            hIcon: icon,
            ..Default::default()
        };
        let hotkey = hotkey.unwrap_or("快捷键不可用，请双击打开");
        let tip = format!("Translate  ·  {hotkey}");
        for (slot, ch) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
            *slot = ch;
        }
        Self {
            data,
            toggle_label: HSTRING::from(format!("显示 / 隐藏\t{hotkey}")),
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
        }
    }

    pub fn install(&self) -> bool {
        unsafe { Shell_NotifyIconW(NIM_ADD, &self.data).as_bool() }
    }

    pub fn popup(&self) -> Result<usize> {
        unsafe {
            let mut pos = POINT::default();
            GetCursorPos(&mut pos)?;
            let menu = CreatePopupMenu()?;
            let result = (|| {
                AppendMenuW(menu, MF_STRING, TOGGLE, &self.toggle_label)?;
                AppendMenuW(menu, MF_STRING, HOME, w!("词典首页"))?;
                AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
                let check = if startup_enabled() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
                AppendMenuW(menu, MF_STRING | check, STARTUP, w!("开机自启"))?;
                AppendMenuW(menu, MF_STRING, HELP, w!("快捷键\tF1"))?;
                AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
                AppendMenuW(menu, MF_STRING, EXIT, w!("退出"))?;

                let _ = SetForegroundWindow(self.data.hWnd);
                let command = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    pos.x,
                    pos.y,
                    None,
                    self.data.hWnd,
                    None,
                );
                let _ = PostMessageW(
                    Some(self.data.hWnd),
                    WM_NULL,
                    Default::default(),
                    Default::default(),
                );
                Ok(command.0 as usize)
            })();
            let _ = DestroyMenu(menu);
            result
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
        }
    }
}

fn startup_command(exe: &str) -> String {
    format!("\"{exe}\" {START_HIDDEN}")
}

fn startup_enabled() -> bool {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY);
    let entry = key.and_then(|k| k.get_value::<String, _>(VALUE));
    match (entry, env::current_exe()) {
        (Ok(entry), Ok(exe)) => {
            entry.eq_ignore_ascii_case(&startup_command(&exe.to_string_lossy()))
        }
        _ => false,
    }
}

pub fn toggle_startup() -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    if startup_enabled() {
        key.delete_value(VALUE)
    } else {
        let exe = env::current_exe()?;
        let command = startup_command(&exe.to_string_lossy());
        key.set_value(VALUE, &command)
    }
}

#[cfg(test)]
mod tests {
    use super::startup_command;

    #[test]
    fn quotes_startup_paths_with_spaces() {
        assert_eq!(
            startup_command(r"C:\My Tools\Translate.exe"),
            r#""C:\My Tools\Translate.exe" --autostart-minimized"#
        );
    }
}
