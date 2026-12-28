#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DesktopDownload {
    Windows,
    Mac,
}

impl DesktopDownload {
    fn detect(platform: &str, touch_points: i32) -> Option<Self> {
        match platform {
            "Win32" | "Win64" => Some(Self::Windows),
            // iPadOS can report MacIntel when requesting desktop sites.
            "MacIntel" if touch_points <= 1 => Some(Self::Mac),
            _ => None,
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn current() -> Option<Self> {
        let navigator = web_sys::window()?.navigator();
        Self::detect(&navigator.platform().ok()?, navigator.max_touch_points())
    }

    #[cfg(target_arch = "wasm32")]
    pub fn start(self) {
        use wasm_bindgen::JsCast;
        let id = match self {
            Self::Windows => "windows-download",
            Self::Mac => "mac-download",
        };
        if let Some(link) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(id))
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        {
            link.click();
        }
    }
}

#[test]
fn desktop_installers_match_browser_platforms() {
    use DesktopDownload::*;
    assert_eq!(DesktopDownload::detect("Win32", 10), Some(Windows));
    assert_eq!(DesktopDownload::detect("MacIntel", 0), Some(Mac));
    assert_eq!(DesktopDownload::detect("MacIntel", 5), None);
    assert_eq!(DesktopDownload::detect("Linux x86_64", 0), None);
    assert_eq!(DesktopDownload::detect("iPhone", 5), None);
}
