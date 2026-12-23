fn main() {
    println!("cargo:rerun-if-changed=assets/window-move.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/window-move.ico")
        .compile()
        .expect("failed to embed the Window Move icon");
}
