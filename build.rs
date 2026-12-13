fn main() {
    winresource::WindowsResource::new()
        .set_icon("launcher/assets/soundspace.ico")
        .set("ProductName", "SoundSpace")
        .compile()
        .unwrap();
}
