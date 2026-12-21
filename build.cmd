@echo off
setlocal
cd /d "%~dp0"
where cargo.exe >nul 2>&1
if errorlevel 1 (
    if not exist ".cargo\tools\rustup\toolchains\stable-x86_64-pc-windows-msvc\bin\cargo.exe" (
        echo Install stable Rust for Windows MSVC and the Windows SDK.
        exit /b 1
    )
    set "PATH=%CD%\.cargo\tools\rustup\toolchains\stable-x86_64-pc-windows-msvc\bin;%PATH%"
    set "CARGO_HOME=%CD%\.cargo\tools\cargo"
)
cargo build --locked --release --target-dir target || exit /b 1
if not exist bin\Publish mkdir bin\Publish
copy /y target\release\Translate.exe bin\Publish\Translate.exe >nul || exit /b 1
echo Built bin\Publish\Translate.exe
