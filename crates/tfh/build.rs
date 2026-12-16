fn main() {
    // the target's OS, not the one the build script runs on
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets");
        println!("cargo:rerun-if-changed=build.rs");
        let mut resource = winresource::WindowsResource::new();
        resource.set("ProductName", "Tri-Force-Madness").set("FileDescription", "Tri-Force-Madness");
        // the player's own icon, kept out of git; w/o one the window shows the game's own
        if std::path::Path::new("assets/own-icon.ico").exists() {
            resource.set_icon("assets/own-icon.ico");
        }
        resource.compile().expect("could not embed the program's details");
    }
}
