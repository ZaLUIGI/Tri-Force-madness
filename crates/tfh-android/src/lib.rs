//! the app Android starts, the game with buttons to touch beside its screens

pub mod pad;

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: zakuro::android::AndroidApp) {
    zakuro::android::run(app, Box::new(pad::Pad::default()));
    // the window system can only be set up once in a process, so the next start needs a new one
    std::process::exit(0);
}
