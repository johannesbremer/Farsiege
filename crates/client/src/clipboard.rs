//! Read plain text only on an explicit Paste action. Browser fields use native HTML editing.
#[cfg(target_os = "macos")]
pub fn read() -> Option<String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    // SAFETY: control runs on the main thread and copies the retained string immediately.
    unsafe { NSPasteboard::generalPasteboard().stringForType(NSPasteboardTypeString) }.map(|s| s.to_string())
}

#[cfg(target_os = "ios")]
pub fn read() -> Option<String> {
    // SAFETY: UIKit pasteboard access is confined to the main thread.
    unsafe { objc2_ui_kit::UIPasteboard::generalPasteboard().string() }.map(|s| s.to_string())
}

#[cfg(target_os = "windows")]
pub fn read() -> Option<String> {
    clipboard_win::get_clipboard_string().ok()
}

#[cfg(target_os = "linux")]
pub fn read(window: &bevy::window::RawHandleWrapper) -> Option<String> {
    let raw_window_handle::RawDisplayHandle::Wayland(display) = window.get_display_handle() else {
        return None;
    };
    // SAFETY: the live Bevy window owns the display for longer than this local clipboard.
    let clipboard = unsafe { smithay_clipboard::Clipboard::new(display.display.as_ptr()) };
    clipboard.load().ok()
}

#[cfg(target_os = "android")]
pub fn read() -> Option<String> {
    use jni::{
        JavaVM,
        objects::{JObject, JString, JValue},
    };
    let app = bevy::android::ANDROID_APP.get()?;
    // SAFETY: AndroidApp owns the VM and the global NativeActivity reference.
    // Neither reference escapes this call or gets deleted as a local reference.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut env = vm.attach_current_thread().ok()?;
    let result: jni::errors::Result<String> = env.with_local_frame(12, |env| {
        let name = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                &activity,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        let clip = env.call_method(manager, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?.l()?;
        let item = env
            .call_method(clip, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[JValue::Int(0)])?
            .l()?;
        let text = env.call_method(item, "getText", "()Ljava/lang/CharSequence;", &[])?.l()?;
        let string = JString::from(env.call_method(text, "toString", "()Ljava/lang/String;", &[])?.l()?);
        Ok(env.get_string(&string)?.into())
    });
    if result.is_err() {
        let _ = env.exception_clear();
    }
    result.ok()
}
