//! Opt-in integration test. Exercises a real STA, the system runtime and the Youdao website.
use super::*;
use std::{
    cell::RefCell,
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    System::Com::*,
    UI::{HiDpi::*, Shell::SHCreateStreamOnFileW, WindowsAndMessaging::*},
};

fn until(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(25);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for WebView2");
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn script(view: &Browser, js: &str) -> String {
    let out = Rc::new(RefCell::new(None));
    let response = out.clone();
    let handler = ExecuteScriptCompletedHandler::create(Box::new(move |hr, value| {
        *response.borrow_mut() = Some(hr.map(|_| value));
        Ok(())
    }));
    unsafe {
        view.web
            .ExecuteScript(&HSTRING::from(js), &handler)
            .unwrap();
    }
    until(|| out.borrow().is_some());
    out.take().unwrap().unwrap()
}

fn capture(view: &Browser, name: &str) -> Result<()> {
    let Some(folder) = env::var_os("TRANSLATE_PREVIEWS") else {
        return Ok(());
    };
    let path = PathBuf::from(folder).join(name);
    let done = Rc::new(Cell::new(false));
    let flag = done.clone();
    unsafe {
        let stream = SHCreateStreamOnFileW(
            &HSTRING::from(path.as_os_str()),
            (STGM_CREATE | STGM_WRITE | STGM_SHARE_EXCLUSIVE).0,
        )?;
        view.web.CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &CapturePreviewCompletedHandler::create(Box::new(move |hr| {
                flag.set(hr.is_ok());
                Ok(())
            })),
        )?;
        until(|| done.get());
    }
    Ok(())
}

fn suspended(view: &Browser) -> bool {
    let mut state = BOOL::default();
    unsafe {
        view.web
            .cast::<ICoreWebView2_3>()
            .unwrap()
            .IsSuspended(&mut state)
            .unwrap();
    }
    state.as_bool()
}

fn readings(view: &Browser) -> String {
    script(
        view,
        r#"[...document.querySelectorAll('.phonetic[data-translate-pinyin]')]
        .map(el => el.dataset.translatePinyin)"#,
    )
}

fn check_pronunciations(view: &Browser) -> Result<()> {
    for query in ["water", "read", "internationalization"] {
        until(|| script(view, "document.readyState === 'complete' && !!window.$nuxt") == "true");
        // Exercise the site's own search, including navigation within the same document.
        script(
            view,
            &format!(
                r#"(() => {{
            const input = document.getElementById('search_input');
            input.value = '{query}';
            input.dispatchEvent(new Event('input', {{ bubbles: true }}));
            document.querySelector('.translate_btn').click();
        }})()"#
            ),
        );
        until(|| {
            script(
                view,
                &format!(
                    "document.querySelector('.word-head .title')?.innerText.trim().startsWith('{query}') && document.querySelectorAll('[data-translate-pinyin]').length === 2 && document.readyState === 'complete'"
                ),
            ) == "true"
        });
        let hints = readings(view);
        println!("{query} {hints}");
        if query == "water" {
            assert_eq!(hints, r#"["wò te","wò te er"]"#);
        } else if query == "read" {
            assert!(hints.contains(" / "));
        } else {
            assert!(hints.contains('ī'));
        }
        assert_eq!(
            script(
                view,
                r#"[...document.querySelectorAll('[data-translate-pinyin]')].every(el => {
            const speaker = el.nextElementSibling.querySelector('.pronounce');
            return speaker && speaker.getBoundingClientRect().right <= innerWidth &&
                getComputedStyle(el, '::after').content.includes(el.dataset.translatePinyin);
        }) && document.documentElement.scrollWidth <= innerWidth"#
            ),
            "true"
        );
        capture(view, &format!("{query}.png"))?;
    }
    Ok(())
}

#[test]
#[ignore = "requires a Windows desktop, WebView2 and access to dict.youdao.com"]
fn webview_roundtrip() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let app = crate::window::create(true)?;
    assert!(!app.visible() && app.page().is_none() && !app.starting.get());
    println!("Tray only. Hotkey registered = {:?}", app.hotkey);
    app.show();
    assert!(app.launch.active.get());
    unsafe {
        SetWindowTextW(app.launch.input, w!("test"))?;
    }
    app.submit();
    until(|| !app.launch.active.get() || (!app.starting.get() && app.page().is_none()));
    let view = app.page().expect("WebView failed to initialize");
    println!(
        "Query state {}",
        script(
            &view,
            "[location.href, document.activeElement.id, document.body.innerText.slice(0,80), innerWidth, document.documentElement.scrollWidth]"
        )
    );
    until(|| script(&view, "document.readyState === 'complete'") == "true");
    capture(&view, "result.png")?;
    assert_eq!(readings(&view), r#"["tè si te","tè si te"]"#);
    assert_eq!(
        script(&view, "document.documentElement.scrollWidth <= innerWidth"),
        "true"
    );
    assert_eq!(
        script(&view, "!!document.querySelector('.word-exp')"),
        "true"
    );
    assert_eq!(
        script(&view, "document.querySelector('#search_input')?.value"),
        r#""test""#
    );
    assert_eq!(
        script(&view, "!!document.getElementById('translate-layout')"),
        "true"
    );

    app.hide();
    until(|| suspended(&view));
    println!("WebView2 reports IsSuspended = true");
    let start = Instant::now();
    app.show();
    until(|| !suspended(&view));
    println!("Resumed in {:?}", start.elapsed());
    for _ in 0..3 {
        app.hide();
        app.show();
    }
    until(|| !suspended(&view));
    println!(
        "Reshow state {}",
        script(
            &view,
            "[document.visibilityState,document.activeElement.id,document.activeElement.selectionEnd]"
        )
    );
    assert_eq!(
        script(
            &view,
            "document.visibilityState === 'visible' && document.activeElement.id === 'search_input' && document.activeElement.selectionEnd === 4"
        ),
        "true"
    );
    app.command(crate::tray::HOME);
    until(|| {
        script(
            &view,
            "location.pathname === '/' && document.readyState === 'complete'",
        ) == "true"
    });
    println!(
        "Home state {}",
        script(
            &view,
            "[document.activeElement.id,innerWidth,document.documentElement.scrollWidth,document.body.innerText.slice(0,80)]"
        )
    );
    capture(&view, "home.png")?;
    assert_eq!(
        script(&view, "document.documentElement.scrollWidth <= innerWidth"),
        "true"
    );
    assert_eq!(
        script(&view, "!!document.querySelector('#search_input')"),
        "true"
    );
    script(
        &view,
        r#"(() => {
        const input = document.getElementById('search_input');
        input.value = '你好';
        input.dispatchEvent(new Event('input', { bubbles: true }));
        document.querySelector('.translate_btn').click();
    })()"#,
    );
    until(|| {
        script(
            &view,
            "location.pathname === '/result' && !!document.querySelector('.word-exp')",
        ) == "true"
    });
    println!(
        "From the web input {}",
        script(&view, "[location.href,document.body.innerText.slice(0,90)]")
    );
    assert_eq!(
        script(&view, "document.querySelector('#search_input')?.value"),
        r#""你好""#
    );
    capture(&view, "chinese.png")?;
    assert_eq!(readings(&view), "[]");
    check_pronunciations(&view)?;
    drop(view);
    app.command(crate::tray::EXIT);
    crate::APP.replace(None);
    drop(app);
    unsafe {
        CoUninitialize();
    }
    Ok(())
}
