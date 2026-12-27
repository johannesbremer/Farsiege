#[cfg(not(target_arch = "wasm32"))]
fn path(key: &str) -> Option<std::path::PathBuf> {
    #[cfg(target_os = "android")]
    let dir = bevy::android::ANDROID_APP.get()?.internal_data_path()?;
    #[cfg(not(target_os = "android"))]
    let dir = directories::ProjectDirs::from("io", "johannesbremer", "Riftward")?.config_dir().to_owned();
    Some(dir.join(key))
}
#[cfg(not(target_arch = "wasm32"))]
pub fn load(key: &str) -> Option<String> {
    std::fs::read_to_string(path(key)?).ok()
}
#[cfg(not(target_arch = "wasm32"))]
pub fn save(key: &str, value: &str) {
    if let Some(file) = path(key)
        && let Some(dir) = file.parent()
        && std::fs::create_dir_all(dir).is_ok()
    {
        let _ = std::fs::write(file, value);
    }
}
#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}
#[cfg(target_arch = "wasm32")]
pub fn load(key: &str) -> Option<String> {
    storage()?.get_item(&format!("riftward.{key}")).ok().flatten()
}
#[cfg(target_arch = "wasm32")]
pub fn save(key: &str, value: &str) {
    if let Some(store) = storage() {
        let _ = store.set_item(&format!("riftward.{key}"), value);
    }
}
