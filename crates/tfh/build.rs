fn main() {
    // the target's OS, not the one the build script runs on
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // a player's own icon, kept out of git, takes the drawn one's place
        let icon = if std::path::Path::new("assets/own-icon.ico").exists() { "assets/own-icon.ico" } else { "assets/icon.ico" };
        println!("cargo:rerun-if-changed=assets");
        println!("cargo:rerun-if-changed=build.rs");
        winresource::WindowsResource::new()
            .set_icon(icon)
            .set("ProductName", "Tri-Force-Madness")
            .set("FileDescription", "Tri-Force-Madness")
            .compile()
            .expect("could not embed the icon");
    }
}
