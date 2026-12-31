mod art;
mod battle;
mod craft;
mod menu;
mod mobile;

use crate::{
    scene::View,
    session::{Action, Page, Session},
    tiles::color,
};
use art::{ICONS, Icon};
use bevy::{
    prelude::*,
    text::{LineBreak, LineHeight},
};

const NAVY: u32 = 0x0b172a;
const PANEL: u32 = 0x162942;
const SOFT: u32 = 0x9caec2;
const WHITE: u32 = 0xf4f8fc;
const GOLD: u32 = 0xffc550;
const TIDE: u32 = 0x4fe0ff;
const FLARE: u32 = 0xff8664;

#[derive(Resource, Default)]
pub struct Hotspots {
    buttons: Vec<(Rect, Action)>,
    pad: Option<mobile::ActionPad>,
}

impl Hotspots {
    pub fn at(&self, pos: Vec2) -> Option<Action> {
        self.buttons
            .iter()
            .rev()
            .find(|(r, _)| r.contains(pos))
            .map(|(_, a)| *a)
            .or_else(|| self.pad.as_ref()?.at(pos))
    }
}

const FONTS: [&[u8]; 6] = [
    include_bytes!("../../../assets/fonts/Barlow-SemiBold.ttf").as_slice(),
    include_bytes!("../../../assets/fonts/BarlowCondensed-Bold.ttf").as_slice(),
    include_bytes!("../../../assets/fonts/BarlowCondensed-ExtraBoldItalic.ttf").as_slice(),
    include_bytes!("../../../assets/fonts/NotoSansSC.ttf"),
    include_bytes!("../../../assets/fonts/NotoSansJP.ttf"),
    include_bytes!("../../../assets/fonts/NotoSans.ttf"),
];

// Measure only changed labels when spawning their Bevy entities. The HUD has
// fixed touch targets, so shrink type within its slot instead of moving controls.
fn fitted_size(text: &str, face: Face, size: f32, width: f32) -> f32 {
    static METRICS: std::sync::LazyLock<[ttf_parser::Face<'static>; FONTS.len()]> =
        std::sync::LazyLock::new(|| {
            FONTS.map(|bytes| ttf_parser::Face::parse(bytes, 0).expect("Font metrics"))
        });
    let font = &METRICS[face as usize];
    let advance: f32 = text
        .chars()
        .map(|ch| {
            font.glyph_index(ch).and_then(|id| font.glyph_hor_advance(id)).unwrap_or(font.units_per_em())
                as f32
        })
        .sum();
    if advance == 0. {
        return size;
    }
    size.min((width - 2.).max(1.) * font.units_per_em() as f32 / advance)
}

#[derive(Resource)]
pub struct Art {
    fonts: [Handle<Font>; FONTS.len()],
    icons: Vec<Handle<Image>>,
    sector: Handle<Image>,
}

pub fn init(mut commands: Commands, mut fonts: ResMut<Assets<Font>>, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(Art {
        fonts: FONTS.map(|bytes| fonts.add(Font::try_from_bytes(bytes.to_vec()).expect("Embedded font"))),
        sector: images.add(mobile::sector_image()),
        icons: ICONS
            .into_iter()
            .map(|icon| {
                let (w, h, bytes) = art::rgba(icon);
                let mut image = crate::tiles::pixels(w, h, bytes);
                if matches!(icon, Icon::Shade | Icon::Fade) {
                    image.sampler = bevy::image::ImageSampler::linear();
                }
                images.add(image)
            })
            .collect(),
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    Body,
    Bold,
    Display,
    Chinese,
    Japanese,
    Cyrillic,
}

impl Face {
    fn localized(self, code: &str, text: &str) -> Self {
        if text.is_ascii() {
            return self;
        }
        match code {
            "zh" => Self::Chinese,
            "ja" => Self::Japanese,
            "uk" => Self::Cyrillic,
            _ => self,
        }
    }
}

#[derive(PartialEq)]
enum Graphic {
    Block,
    Sector(Rot2),
    Image(Icon),
    Text(String, Face, f32, Justify),
}

#[derive(PartialEq)]
pub struct Element {
    rect: Rect,
    color: Color,
    kind: Graphic,
}

pub type RenderCache = Vec<(Element, Entity)>;

struct Screen {
    language: &'static str,
    w: f32,
    h: f32,
    scale: f32,
    mouse: Option<Vec2>,
    touch: bool,
    elements: Vec<Element>,
    spots: Vec<(Rect, Action)>,
    pad: Option<mobile::ActionPad>,
}

pub fn scale(window: &Window, g: &Session) -> f32 {
    // Let landscape phones use the spare width instead of reserving desktop margins.
    let height = match g.page {
        Page::Menu if g.touch.active && !g.show_info => 580.,
        Page::Play if g.touch.active && !g.list => 580.,
        Page::Pause | Page::Guide | Page::Craft if g.touch.active => 680.,
        _ => 760.,
    };
    (window.width() / 1280.).min(window.height() / height).max(0.1)
}

impl Screen {
    fn new(window: &Window, g: &Session) -> Self {
        let scale = scale(window, g);
        Self {
            language: g.lang.code(),
            w: window.width() / scale,
            h: window.height() / scale,
            scale,
            touch: g.touch.active,
            mouse: g.cursor.map(|p| p / scale),
            elements: Vec::with_capacity(150),
            spots: vec![],
            pad: None,
        }
    }
    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let k = self.scale;
        Rect::new((x * k).round(), (y * k).round(), ((x + w) * k).round(), ((y + h) * k).round())
    }
    fn button(&mut self, a: Action, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.spots.push((self.area(x, y, w, h), a));
        self.mouse.is_some_and(|p| Rect::new(x, y, x + w, y + h).contains(p))
    }
    fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32, alpha: f32) {
        if w <= 0. || h <= 0. || alpha <= 0. {
            return;
        }
        self.elements.push(Element {
            rect: self.area(x, y, w, h),
            color: color(c).with_alpha(alpha),
            kind: Graphic::Block,
        });
    }
    fn plate(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.fill(x, y, w, h, c, 1.);
    }
    fn icon(&mut self, icon: Icon, x: f32, y: f32, size: f32) {
        self.image(icon, x, y, size, size, Color::WHITE);
    }
    fn image(&mut self, icon: Icon, x: f32, y: f32, w: f32, h: f32, c: Color) {
        self.elements.push(Element { rect: self.area(x, y, w, h), color: c, kind: Graphic::Image(icon) });
    }
    #[allow(clippy::too_many_arguments)]
    fn label(
        &mut self,
        msg: impl Into<String>,
        x: f32,
        y: f32,
        w: f32,
        size: f32,
        face: Face,
        c: u32,
        justify: Justify,
    ) {
        let msg = msg.into();
        let face = face.localized(self.language, &msg);
        self.elements.push(Element {
            rect: self.area(x, y, w, size * 1.22),
            color: color(c),
            kind: Graphic::Text(msg, face, (size * self.scale).round(), justify),
        });
    }
    fn text(&mut self, msg: impl Into<String>, x: f32, y: f32, w: f32, size: f32, c: u32) {
        self.label(msg, x, y, w, size, Face::Body, c, Justify::Left);
    }
    fn bold(&mut self, msg: impl Into<String>, x: f32, y: f32, w: f32, size: f32, c: u32) {
        self.label(msg, x, y, w, size, Face::Bold, c, Justify::Left);
    }
    fn center(&mut self, msg: impl Into<String>, x: f32, y: f32, w: f32, size: f32, c: u32) {
        self.label(msg, x, y, w, size, Face::Bold, c, Justify::Center);
    }
    fn title(&mut self, msg: impl Into<String>, x: f32, y: f32, w: f32, size: f32, c: u32) {
        self.label(msg, x, y, w, size, Face::Display, c, Justify::Left);
    }
    fn key(&mut self, msg: &str, x: f32, y: f32, w: f32) {
        if self.touch {
            return;
        }
        self.plate(x, y + 2., w, 25., 0x627e98);
        self.plate(x, y, w, 23., 0xd8e8f4);
        self.plate(x + 2., y, w - 4., 2., 0xffffff);
        self.center(msg, x + 1., y + 1., w - 2., 16., NAVY);
    }
    fn shortcut(&mut self, action: Action, label: &str, key: &str, x: f32, y: f32, w: f32) {
        if self.touch {
            return self.button_label(action, label, x, y, w);
        }
        let on = self.button(action, x, y, w, 44.);
        self.plate(x, y, w, 44., if on { 0x335675 } else { PANEL });
        let width = (key.chars().count() as f32 * 9. + 13.).max(27.);
        self.key(key, x + 10., y + 9., width);
        let inset = width + 10.;
        self.center(label, x + inset + 6., y + 9., w - inset - 12., 20., if on { GOLD } else { WHITE });
    }
    fn button_label(&mut self, action: Action, msg: &str, x: f32, y: f32, w: f32) {
        let on = self.button(action, x, y, w, 44.);
        self.fill(x, y, w, 44., if on { 0x335675 } else { PANEL }, 0.98);
        self.center(msg, x, y + 8., w, 21., if on { GOLD } else { WHITE });
    }
}

fn spawn(commands: &mut Commands, art: &Art, e: &Element, index: usize) -> Entity {
    let mut node = Node {
        position_type: PositionType::Absolute,
        left: px(e.rect.min.x),
        top: px(e.rect.min.y),
        width: px(e.rect.width()),
        height: px(e.rect.height()),
        ..default()
    };
    if let Graphic::Text(_, _, _, justify) = &e.kind {
        node.justify_content = match justify {
            Justify::Center => JustifyContent::Center,
            Justify::Right => JustifyContent::FlexEnd,
            _ => JustifyContent::FlexStart,
        };
        node.align_items = AlignItems::Center;
    }
    let mut entity = commands.spawn((node, GlobalZIndex(index as i32)));
    match &e.kind {
        Graphic::Block => {
            entity.insert(BackgroundColor(e.color));
        }
        Graphic::Sector(rotation) => {
            entity.insert((
                UiTransform::from_rotation(*rotation),
                ImageNode { image: art.sector.clone(), color: e.color, ..default() },
            ));
        }
        Graphic::Image(icon) => {
            entity.insert(ImageNode {
                image: art.icons[*icon as usize].clone(),
                color: e.color,
                ..default()
            });
        }
        Graphic::Text(s, face, size, _) => {
            let size = fitted_size(s, *face, *size, e.rect.width());
            entity.with_child((
                Node { flex_shrink: 0., ..default() },
                Text::new(s.clone()),
                TextColor(e.color),
                TextFont { font: art.fonts[*face as usize].clone(), font_size: size, ..default() },
                LineHeight::Px(size * 1.15),
                TextLayout::new(Justify::Left, LineBreak::NoWrap),
            ));
        }
    }
    entity.id()
}

// Keep stable UI entities alive. Only changed elements are submitted to Bevy's layout engine.
pub fn draw(
    mut commands: Commands,
    art: Res<Art>,
    g: Res<Session>,
    window: Single<&Window>,
    view: Single<(&Transform, &Projection), With<View>>,
    mut spots: ResMut<Hotspots>,
    mut previous: Local<RenderCache>,
) {
    let mut ui = Screen::new(&window, &g);
    let (eye, lens) = view.into_inner();
    if g.on_map() {
        battle::hud(&mut ui, &g, eye, lens);
    }
    match g.page {
        Page::Menu => menu::lobby(&mut ui, &g),
        Page::Teams => menu::teams(&mut ui, &g),
        Page::Connecting => menu::connecting(&mut ui, &g),
        Page::Pause => menu::pause(&mut ui, &g),
        Page::Guide => menu::guide(&mut ui, &g),
        Page::Craft => craft::panel(&mut ui, &g),
        Page::Play => (),
    }
    if g.page == Page::Play
        && let Some(perf) = &g.performance
    {
        let lines = &perf.lines;
        if !lines[0].is_empty() {
            let count = if lines[2].is_empty() { 2 } else { 3 };
            ui.fill(24., 116., 262., 10. + count as f32 * 20., NAVY, 0.9);
            for (i, line) in lines[..count].iter().enumerate() {
                ui.text(line, 32., 120. + i as f32 * 20., 246., 16., WHITE);
            }
        }
    }
    if let Some(dialog) = g.name_dialog {
        menu::name_editor(&mut ui, &g, dialog);
    }
    if g.touch.active {
        mobile::overlay(&mut ui, &g);
    }
    #[cfg(target_arch = "wasm32")]
    crate::browser_fields::show(&g, window.size(), &ui.spots);
    *spots = Hotspots { buttons: ui.spots, pad: ui.pad };
    while previous.len() > ui.elements.len() {
        commands.entity(previous.pop().unwrap().1).despawn();
    }
    for (i, e) in ui.elements.into_iter().enumerate() {
        if let Some((old, id)) = previous.get_mut(i) {
            if *old != e {
                commands.entity(*id).despawn();
                *id = spawn(&mut commands, &art, &e, i);
                *old = e;
            }
        } else {
            let id = spawn(&mut commands, &art, &e, i);
            previous.push((e, id));
        }
    }
}

#[cfg(test)]
mod localization_tests {
    use super::*;
    use crate::{
        locale::Texts,
        session::{Kind, Options},
    };

    #[test]
    fn touch_pad_splits_diagonals_and_leaves_the_outer_rim_free() {
        use rift_arena::key;
        let mut g = Session::new(&Options::default());
        g.page = Page::Play;
        g.touch.active = true;
        g.input.item = rift_arena::Item::Blade;
        for (width, height) in [(844., 390.), (812., 304.), (1280., 720.)] {
            let mut window = Window::default();
            window.resolution.set(width, height);
            let mut ui = Screen::new(&window, &g);
            mobile::overlay(&mut ui, &g);
            let center = ui.pad.as_ref().unwrap().center;
            let spots = Hotspots { buttons: ui.spots, pad: ui.pad };
            let at = |x, y| spots.at(center + Vec2::new(x, y) * ui.scale);
            assert!(at(-60., -61.) == Some(Action::Hold(key::ACTION)));
            assert!(at(-61., -60.) == Some(Action::Hold(key::JUMP)));
            assert!(at(60., 61.) == Some(Action::Crouch));
            assert!(at(61., 60.) == Some(Action::OpenCraft));
            assert!(at(0., -180.) == Some(Action::Hold(key::ACTION)));
            assert!(at(0., -190.).is_none());
            assert!(at(-120., -120.).is_none());
            let last_slot = Vec2::new(ui.w * 0.5 + 248., ui.h - 57.) * ui.scale;
            assert!(spots.at(last_slot) == Some(Action::Select(g.belt[8])));
        }
    }

    #[test]
    fn touch_overlay_has_one_item_action_that_follows_selection() {
        use rift_arena::{Item, key};
        let mut g = Session::new(&Options::default());
        g.page = Page::Play;
        g.touch.active = true;
        g.lang = Texts::new("en");
        for (item, label) in [
            (Item::Blade, "ATTACK"),
            (Item::Axe, "MINE / HIT"),
            (Item::Bow, "DRAW"),
            (Item::Brick, "BUILD"),
            (Item::Bucket, "WATER"),
            (Item::Tnt, "PLACE"),
        ] {
            g.input.item = item;
            let mut ui = Screen::new(&Window::default(), &g);
            mobile::overlay(&mut ui, &g);
            let pad = ui.pad.unwrap();
            let top = pad.center - Vec2::Y * 114. * ui.scale;
            assert!(pad.at(top) == Some(Action::Hold(key::ACTION)));
            let rect = Rect::from_center_size(top, Vec2::splat(100. * ui.scale));
            assert!(
                ui.elements.iter().any(|e| rect.contains(e.rect.center())
                    && matches!(&e.kind, Graphic::Text(s, ..) if s == label)),
                "{label}"
            );
        }
    }

    #[test]
    fn info_panel_shows_the_build_and_only_offers_supported_updates() {
        let mut g = Session::new(&Options::default());
        let render = |g: &Session| {
            let mut ui = Screen::new(&Window::default(), g);
            menu::lobby(&mut ui, g);
            ui
        };
        let version = format!("v{}", menu::game_version());
        let shows_version = |ui: &Screen| {
            ui.elements.iter().any(|e| matches!(&e.kind, Graphic::Text(s, ..) if s == &version))
        };
        let closed = render(&g);
        assert!(closed.spots.iter().any(|(_, a)| *a == Action::Info));
        assert!(!shows_version(&closed));
        g.show_info = true;
        let open = render(&g);
        assert!(shows_version(&open));
        let name = |ui: &Screen| ui.spots.iter().find(|(_, a)| *a == Action::Rename).unwrap().0;
        assert!(name(&open).min.y > name(&closed).min.y);
        assert!(closed.spots.iter().any(|(_, a)| *a == Action::Rename));
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            use crate::updater::Updater;
            let can_check = |ui: &Screen| ui.spots.iter().any(|(_, a)| *a == Action::CheckUpdates);
            assert!(!can_check(&open));
            for state in [Updater::UpToDate, Updater::CheckFailed] {
                g.updater = state;
                let panel = render(&g);
                assert!(can_check(&panel));
                let check = panel.spots.iter().find(|(_, a)| *a == Action::CheckUpdates).unwrap().0;
                assert!(name(&panel).min.y > check.max.y);
                g.show_info = false;
                assert!(!can_check(&render(&g)));
                g.show_info = true;
            }
            g.updater = Updater::Available("v0.1.10".into());
            let offer = render(&g);
            assert!(!can_check(&offer));
            assert!(offer.spots.iter().any(|(_, a)| *a == Action::InstallUpdate));
        }
    }

    #[test]
    fn saved_name_replaces_the_placeholder_and_remains_editable() {
        let mut g = Session::new(&Options::default());
        for name in [None, rift_arena::PlayerName::parse("Ace")] {
            g.default_name = name;
            let mut ui = Screen::new(&Window::default(), &g);
            menu::lobby(&mut ui, &g);
            let shows = |label: &str| {
                ui.elements.iter().any(|e| matches!(&e.kind, Graphic::Text(s, ..) if s == label))
            };
            assert_eq!(shows(g.lang.default_name()), name.is_none());
            assert_eq!(shows("Ace"), name.is_some());
            assert!(ui.spots.iter().any(|(_, a)| *a == Action::Rename));
        }
    }

    #[test]
    fn localized_panels_fit_and_keep_the_same_controls() {
        let window = Window::default();
        let mut g = Session::new(&Options::default());
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            g.updater = crate::updater::Updater::Available("v0.1.10".into());
        }
        let mut english = None;
        for code in crate::locale::LANGUAGES.map(|l| l.0).into_iter().chain(["pseudo"]) {
            g.lang = Texts::new(code);
            let mut ui = Screen::new(&window, &g);
            for touch in [false, true] {
                g.touch.active = touch;
                ui.touch = touch;
                for kind in [Kind::Bots, Kind::Online] {
                    g.kind = kind;
                    for show in [false, true] {
                        g.show_info = show;
                        menu::lobby(&mut ui, &g);
                    }
                }
                menu::guide(&mut ui, &g);
                menu::pause(&mut ui, &g);
                craft::panel(&mut ui, &g);
            }
            assert!(ui.spots.iter().any(|(_, a)| *a == Action::Language));
            assert!(english.get_or_insert_with(|| ui.spots.clone()) == &ui.spots);
            for e in ui.elements {
                if let Graphic::Text(text, face, size, _) = e.kind {
                    let actual = fitted_size(&text, face, size, e.rect.width());
                    if code != "pseudo" {
                        assert!(actual >= 13. * ui.scale, "{code} {text} shrank to {actual}");
                    }
                    assert!(e.rect.min.x >= 0. && e.rect.max.x <= window.width() + 1., "{text}");
                }
            }
        }
    }

    #[test]
    fn countdown_lists_connected_seats_and_preserves_random_after_assignment() {
        use rift_arena::{PlayerName, Seat};
        let mut g = Session::new(&Options::default());
        g.lang = Texts::new("en");
        g.page = Page::Teams;
        g.game.state.countdown = 30;
        g.connection = Some(0);
        for (i, name) in ["Pine", "Oak", "Birch", "Elm"].into_iter().enumerate() {
            g.game.state.seats[i] = Some(Seat {
                name: PlayerName::parse(name),
                player: (i < 3).then_some(i),
                random: i == 2,
                ..default()
            });
        }
        let mut ui = Screen::new(&Window::default(), &g);
        menu::teams(&mut ui, &g);
        let labels: Vec<_> = ui
            .elements
            .iter()
            .filter_map(|e| match &e.kind {
                Graphic::Text(s, ..) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        assert!(labels.windows(2).any(|pair| pair == ["TIDE", "Pine"]));
        assert!(labels.windows(2).any(|pair| pair == ["FLARE", "Oak"]));
        assert!(labels.windows(3).any(|group| group == ["RANDOM", "Birch", "Elm"]));
        assert!(!labels.iter().any(|label| label.contains("PLAYERS") || label.contains("No pick")));
    }

    #[test]
    fn translated_solo_lobby_keeps_every_bot_setting_selectable() {
        use rift_arena::BotSkill;
        let mut g = Session::new(&Options::default());
        g.skill = BotSkill::Off;
        for (code, _) in crate::locale::LANGUAGES {
            g.lang = Texts::new(code);
            let mut ui = Screen::new(&Window::default(), &g);
            menu::lobby(&mut ui, &g);
            let shows = |label: &str| {
                ui.elements.iter().any(|e| matches!(&e.kind, Graphic::Text(s, ..) if s == label))
            };
            assert!(shows(g.lang.mode_flag()));
            for skill in BotSkill::ALL {
                assert!(shows(g.lang.skill(skill)));
                assert!(ui.spots.iter().any(|(_, a)| *a == Action::Skill(skill)));
            }
        }
    }

    #[test]
    fn embedded_fonts_cover_every_translation() {
        for (code, name) in crate::locale::LANGUAGES {
            let path = format!("{}/locales/{code}/game.ftl", env!("CARGO_MANIFEST_DIR"));
            let catalog = std::fs::read_to_string(path).unwrap();
            for face in [Face::Body, Face::Bold, Face::Display] {
                let font = ttf_parser::Face::parse(FONTS[face.localized(code, name) as usize], 0).unwrap();
                for ch in catalog.chars().chain(name.chars()).filter(|ch| !ch.is_whitespace()) {
                    assert!(font.glyph_index(ch).is_some(), "{code}: missing glyph {ch}");
                }
            }
        }
    }
}
