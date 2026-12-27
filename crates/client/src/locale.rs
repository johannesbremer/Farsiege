//! All display text stays on the client. Room codes, map IDs and team names are shared.
use fluent_static::{LanguageAware, MessageBundle};
use rift_arena::{BotSkill, Mode, Recipe};

#[allow(clippy::all, dead_code)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/messages.rs"));
}
use generated::Messages;
include!(concat!(env!("OUT_DIR"), "/labels.rs"));

pub struct Texts {
    pub messages: Messages,
    labels: Vec<fluent_static::Message>,
}

const LANGUAGES: [(&str, &str); 5] =
    [("en", "English"), ("fr", "Français"), ("de", "Deutsch"), ("es", "Español"), ("it", "Italiano")];

pub fn supported(tag: &str) -> Option<&'static str> {
    let base = tag.trim().split(['-', '_', '.']).next()?;
    LANGUAGES.iter().find(|(code, _)| code.eq_ignore_ascii_case(base)).map(|l| l.0)
}

pub fn preferred() -> &'static str {
    crate::preferences::load("language")
        .as_deref()
        .and_then(supported)
        .or_else(|| sys_locale::get_locale().as_deref().and_then(supported))
        .unwrap_or("en")
}

impl Texts {
    pub fn new(code: &str) -> Self {
        let mut messages = Messages::get(code).unwrap_or_default();
        // All current scripts are LTR. Keep interpolated values free of invisible direction marks.
        messages.set_use_isolating(false);
        let mut labels = Self::cache(&messages);
        if code == "pseudo" {
            for label in &mut labels {
                *label = format!("[{label}{}]", "~".repeat(label.chars().count().div_ceil(3))).into();
            }
        }
        Self { messages, labels }
    }
    fn index(&self) -> usize {
        LANGUAGES.iter().position(|(id, _)| *id == self.messages.language_id()).unwrap_or(0)
    }
    pub fn name(&self) -> &'static str {
        LANGUAGES[self.index()].1
    }
    pub fn cycle(&mut self) {
        let code = LANGUAGES[(self.index() + 1) % LANGUAGES.len()].0;
        *self = Self::new(code);
        crate::preferences::save("language", code);
        #[cfg(target_arch = "wasm32")]
        if let Some(root) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.document_element()) {
            let _ = root.set_attribute("lang", code);
        }
    }
    pub fn decimal(&self, n: f32) -> String {
        let value = format!("{n:.1}");
        if self.messages.language_id() == "en" { value } else { value.replace('.', ",") }
    }
    pub fn order(&self, order: rift_arena::TeamOrder) -> &str {
        use rift_arena::TeamOrder::*;
        match order {
            Defend => self.order_defend(),
            Escort => self.escort(),
            Bridge => self.bridge(),
            Push => self.order_push(),
        }
    }

    pub fn skill(&self, skill: BotSkill) -> &str {
        match skill {
            BotSkill::Off => self.bots_off(),
            BotSkill::Easy => self.bots_easy(),
            BotSkill::Normal => self.bots_normal(),
            BotSkill::Hard => self.bots_hard(),
        }
    }
    pub fn mode(&self, mode: Mode) -> &str {
        match mode {
            Mode::Core => self.mode_core(),
            Mode::Flag => self.mode_flag(),
        }
    }
    pub fn recipe(&self, r: Recipe) -> &str {
        match r {
            Recipe::Plate => self.armor(),
            Recipe::Blade => self.iron_sword(),
            Recipe::Axe => self.iron_axe(),
            Recipe::Ladders => self.ladders(),
            Recipe::Stairs => self.stairs(),
            Recipe::Buttons => self.buttons(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_are_complete() {
        assert!(MISSING.is_empty(), "Missing translations: {MISSING:?}");
        assert_eq!(Messages::supported_language_ids().len(), LANGUAGES.len());
    }

    #[test]
    fn regional_variants_and_unsupported_languages() {
        assert_eq!(supported("de_AT.UTF-8"), Some("de"));
        assert_eq!(supported("FR-ca"), Some("fr"));
        assert_eq!(supported("es-MX"), Some("es"));
        assert_eq!(supported("it-CH"), Some("it"));
        assert_eq!(supported("fi"), None);
        assert_eq!(Texts::new("fi").play_offline(), "PLAY OFFLINE");
        assert!(Texts::new("pseudo").play_offline().len() > "PLAY OFFLINE".len());
    }

    #[test]
    fn translated_values_preserve_argument_roles_and_local_punctuation() {
        for (code, name) in LANGUAGES {
            let l = Texts::new(code);
            assert_eq!(l.name(), name);
            assert_eq!(l.decimal(2.5), if code == "en" { "2.5" } else { "2,5" });
            assert!(l.messages.offline_summary(4, 7).contains("4v4"));
            assert!(l.messages.offline_summary(4, 7).contains('7'));
            assert!(l.messages.stats(11, 22, 33).contains("33"));
            assert_eq!(l.messages.page(2, 4).split_once(' ').unwrap().1, "2 / 4");
            assert!(l.messages.stolen("Ibis", "Flare").starts_with("Ibis"));
            assert!(l.messages.stolen("Ibis", "Flare").contains("Flare"));
            assert!(l.messages.room_name("friends-42").contains("friends-42"));
        }
        let de = Texts::new("de");
        assert_eq!(de.recipe(Recipe::Blade), "Eisenschwert");
        assert!(de.messages.need_bricks(1).contains("fehlt"));
        assert!(de.messages.need_bricks(2).contains("fehlen"));
    }
}
