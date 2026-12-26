fn main() {
    winresource::WindowsResource::new()
        .set_icon("nook.ico")
        .compile()
        .unwrap();
}
