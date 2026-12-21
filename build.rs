fn main() {
    println!("cargo:rerun-if-changed=app.ico");
    winresource::WindowsResource::new()
        .set_icon("app.ico")
        .set("ProductName", "Translate")
        .set("FileDescription", "Translate")
        .compile()
        .expect("Cannot embed app.ico. Install the Windows SDK with MSVC.");
}
