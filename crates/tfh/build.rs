fn main() {
    // the target's OS, not the one the build script runs on
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .set("ProductName", "Tri-Force-Madness")
            .set("FileDescription", "Tri-Force-Madness")
            .compile()
            .expect("could not embed the icon");
    }
}
