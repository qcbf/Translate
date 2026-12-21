use std::{cell::Cell, env, fmt::Write, path::PathBuf, rc::Rc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        Foundation::*,
        UI::WindowsAndMessaging::{GetClientRect, PostMessageW, WM_COMMAND},
    },
    core::{BOOL, Error, HSTRING, Interface, PCWSTR, Result, w},
};

use crate::{BROWSER_FAILED, DOCUMENT_READY, shortcut};

#[cfg(test)]
mod live;

pub const HOME: &str = "https://dict.youdao.com/";
const PAGE_SCRIPT: &str = concat!(
    "(() => { 'use strict'; if (window !== window.top || location.origin !== 'https://dict.youdao.com') return;\n",
    include_str!("../web/pinyin.js"),
    "\n",
    include_str!("../web/app.js"),
    "\n})();"
);

pub fn lookup_url(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return HOME.to_string();
    }
    let mut url = format!("{HOME}result?word=");
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            url.push(byte as char);
        } else {
            let _ = write!(url, "%{byte:02X}");
        }
    }
    // The site's result view returns "not found" for ordinary words without a language pair.
    url.push_str("&lang=en");
    url
}

pub struct Browser {
    window: HWND,
    controller: ICoreWebView2Controller,
    web: ICoreWebView2,
    active: Cell<bool>,
}

impl Drop for Browser {
    fn drop(&mut self) {
        unsafe {
            let _ = self.controller.Close();
        }
    }
}

fn failed(hwnd: HWND, err: Error) {
    unsafe {
        let _ = PostMessageW(
            Some(hwnd),
            BROWSER_FAILED,
            WPARAM(err.code().0 as usize),
            LPARAM(0),
        );
    }
}

impl Browser {
    // The STA keeps dispatching messages at every stage. No nested wait loop.
    pub fn begin(hwnd: HWND) -> Result<()> {
        let path = if cfg!(test) {
            env::temp_dir().join("TranslateTests").join("WebView2")
        } else {
            env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(env::temp_dir)
                .join("Translate")
                .join("WebView2")
        };
        let on_controller = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |result, controller| {
                let setup = result
                    .and_then(|_| controller.ok_or_else(|| Error::from(E_POINTER)))
                    .and_then(|controller| Self::attach(hwnd, controller));
                if let Err(err) = setup {
                    failed(hwnd, err);
                }
                Ok(())
            },
        ));
        let on_environment = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |result, environment| {
                let setup = result
                    .and_then(|_| environment.ok_or_else(|| Error::from(E_POINTER)))
                    .and_then(|env| unsafe {
                        env.CreateCoreWebView2Controller(hwnd, &on_controller)
                    });
                if let Err(err) = setup {
                    failed(hwnd, err);
                }
                Ok(())
            },
        ));
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &HSTRING::from(path.as_os_str()),
                None,
                &on_environment,
            )
        }
    }

    fn attach(hwnd: HWND, controller: ICoreWebView2Controller) -> Result<()> {
        unsafe {
            let web = controller.CoreWebView2()?;
            let view = Rc::new(Self {
                window: hwnd,
                controller,
                web,
                active: Cell::new(true),
            });
            view.controller.SetIsVisible(false)?;
            view.resize();
            let settings = view.web.Settings()?;
            settings.SetIsStatusBarEnabled(false)?;
            settings.SetIsWebMessageEnabled(false)?;
            settings.SetAreHostObjectsAllowed(false)?;
            view.events()?;

            // Register the origin-scoped style before the first real navigation.
            let ready = view.clone();
            let installed = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
                move |result, _| {
                    if let Err(err) = result {
                        failed(hwnd, err);
                    } else if let Some(app) = crate::current() {
                        app.browser_ready(ready);
                    }
                    Ok(())
                },
            ));
            view.web
                .AddScriptToExecuteOnDocumentCreated(&HSTRING::from(PAGE_SCRIPT), &installed)
        }
    }

    fn events(&self) -> Result<()> {
        let hwnd = self.window;
        // Event handlers are owned by the controller and capture only the parent HWND.
        // Closing the controller releases the registrations.
        let mut token = 0;
        unsafe {
            self.controller.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                        args.KeyEventKind(&mut kind)?;
                        if matches!(
                            kind,
                            COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                                | COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                        ) {
                            let mut key = 0;
                            args.VirtualKey(&mut key)?;
                            if let Some(cmd) = shortcut(key) {
                                args.SetHandled(true)?;
                                let mut flags = 0;
                                args.KeyEventLParam(&mut flags)?;
                                if crate::move_repeat(cmd, flags) {
                                    return Ok(());
                                }
                                // WebView2 blocks cross-process calls inside this callback.
                                PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(cmd), LPARAM(0))?;
                            }
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            self.web.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(
                &DOMContentLoadedEventHandler::create(Box::new(move |_, _| {
                    PostMessageW(Some(hwnd), DOCUMENT_READY, WPARAM(0), LPARAM(0))
                })),
                &mut token,
            )?;
            self.web.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut success = BOOL::default();
                        args.IsSuccess(&mut success)?;
                        if !success.as_bool() {
                            let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                            args.WebErrorStatus(&mut status)?;
                            if status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                                // Expose Edge's error page and its reload button even when offline.
                                PostMessageW(Some(hwnd), DOCUMENT_READY, WPARAM(1), LPARAM(0))?;
                            }
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            self.web.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                        args.ProcessFailedKind(&mut kind)?;
                        if matches!(
                            kind,
                            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                                | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                        ) {
                            failed(hwnd, Error::from(E_FAIL));
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            self.web.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |sender, args| {
                    if let (Some(web), Some(args)) = (sender, args) {
                        let mut uri = windows::core::PWSTR::null();
                        args.Uri(&mut uri)?;
                        let uri = CoTaskMemPWSTR::from(uri);
                        if uri.to_string().starts_with(HOME) {
                            args.SetHandled(true)?;
                            web.Navigate(*uri.as_ref().as_pcwstr())?;
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )
        }
    }

    pub fn navigate(&self, url: &str) -> Result<()> {
        unsafe { self.web.Navigate(&HSTRING::from(url)) }
    }

    pub fn resize(&self) {
        unsafe {
            let mut rect = RECT::default();
            if GetClientRect(self.window, &mut rect).is_ok() {
                let _ = self.controller.SetBounds(rect);
            }
        }
    }

    pub fn moved(&self) {
        unsafe {
            let _ = self.controller.NotifyParentWindowPositionChanged();
        }
    }

    pub fn show(&self) {
        unsafe {
            let _ = self.controller.SetIsVisible(true);
        }
    }

    pub fn focus(&self) {
        unsafe {
            let _ = self
                .controller
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            let _ = self
                .web
                .ExecuteScript(w!("window.translateFocus?.()"), None);
        }
    }

    fn memory_target(&self, level: COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL) {
        if let Ok(view) = self.web.cast::<ICoreWebView2_19>() {
            unsafe {
                let _ = view.SetMemoryUsageTargetLevel(level);
            }
        }
    }

    pub fn suspend(self: &Rc<Self>) {
        if !self.active.replace(false) {
            return;
        }
        unsafe {
            let _ = self.controller.SetIsVisible(false);
            self.memory_target(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
            let Ok(view) = self.web.cast::<ICoreWebView2_3>() else {
                return;
            };
            let weak = Rc::downgrade(self);
            let _ = view.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(
                move |result, suspended| {
                    // Show can win the race against asynchronous suspension.
                    if result.is_ok()
                        && suspended
                        && let Some(view) = weak.upgrade()
                        && view.active.get()
                    {
                        view.resume_web();
                    }
                    Ok(())
                },
            )));
        }
    }

    fn resume_web(&self) {
        if let Ok(view) = self.web.cast::<ICoreWebView2_3>() {
            unsafe {
                let _ = view.Resume();
            }
        }
    }

    pub fn resume(&self) {
        if !self.active.replace(true) {
            self.memory_target(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
            self.resume_web();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_one_utf8_query_parameter() {
        assert_eq!(
            lookup_url("  中 文+&?#%  "),
            format!("{HOME}result?word=%E4%B8%AD%20%E6%96%87%2B%26%3F%23%25&lang=en")
        );
        assert_eq!(
            lookup_url("C++"),
            format!("{HOME}result?word=C%2B%2B&lang=en")
        );
        assert_eq!(lookup_url("  "), HOME);
    }
}
