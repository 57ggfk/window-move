fn main() {
    println!("cargo:rerun-if-changed=assets/window-move.ico");
    let version = env!("CARGO_PKG_VERSION");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/window-move.ico");
    res.set("ProductName", "Window Move");
    res.set("FileDescription", "Window Move screen layout manager");
    res.set("ProductVersion", version);
    res.set("FileVersion", version);
    res.set("OriginalFilename", "window-move.exe");
    res.set(
        "LegalCopyright",
        "Copyright (c) 2026 window-move contributors",
    );
    res.compile()
        .expect("failed to embed the Window Move resources");
}
