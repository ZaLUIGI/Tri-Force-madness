//! the app Android starts, the game with buttons to touch beside its screens

pub mod pad;

#[cfg(target_os = "android")]
mod entry {
    use std::ffi::c_void;

    use zakuro::android::ndk_sys::ANativeActivity;

    extern "C" {
        fn ANativeActivity_onCreate(activity: *mut ANativeActivity, saved: *mut c_void, saved_size: usize);
        fn _exit(code: i32) -> !;
    }

    /// what the manifest has Android start
    /// closing the activity waits for android_main to return, which winit never tells it to do, so the process ends there
    #[no_mangle]
    unsafe extern "C" fn tfh_on_create(activity: *mut ANativeActivity, saved: *mut c_void, saved_size: usize) {
        ANativeActivity_onCreate(activity, saved, saved_size);
        (*(*activity).callbacks).onDestroy = Some(quit);
    }

    unsafe extern "C" fn quit(_activity: *mut ANativeActivity) {
        _exit(0);
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: zakuro::android::AndroidApp) {
    zakuro::android::run(app, Box::new(pad::Pad::default()));
    // the window system can only be set up once in a process, so the next start needs a new one
    std::process::exit(0);
}
