use crate::{
    hud::Hotspots,
    net::{Failure, Link, valid_room, valid_server},
};
use bevy::{
    input::{
        keyboard::KeyboardInput,
        mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    },
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};
use rift_arena::{
    Arena, BotSkill, DT, Effect, Event, Frame, Game, Input, Item, MAX_SLOTS, PlayerName, Recipe, Team,
    TeamChoice, key, movement, world::Terrain,
};
use std::collections::VecDeque;

const DEFAULT_ROOM: &str = "public";
pub const DEFAULT_SERVER: &str = "wss://server.farsiege.app";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Menu,
    Connecting,
    Teams,
    Play,
    Craft,
    Pause,
    Guide,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bots,
    Online,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NameDialog {
    Default,
    Join,
    Match,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Room,
    Server,
}

impl Field {
    fn accepts(self, ch: char) -> bool {
        ch.is_ascii_alphanumeric()
            || ch == '-'
            || (self == Self::Name && ch == '_')
            || (self == Self::Server && ".:/[]".contains(ch))
    }

    fn len(self, session: &Session) -> usize {
        match self {
            Self::Room => session.room.len(),
            Self::Server => session.server.len(),
            Self::Name => session.name_text.len(),
        }
    }

    fn limit(self) -> usize {
        match self {
            Self::Room => 24,
            Self::Server => 192,
            Self::Name => 16,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    InstallUpdate,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    CheckUpdates,
    #[cfg(target_arch = "wasm32")]
    Download(crate::desktop_download::DesktopDownload),
    Info,
    Skill(BotSkill),
    Choose(TeamChoice),
    Arena(Arena),
    Kind(Kind),
    Select(Item),
    Crouch,
    Roster,
    RosterPage,
    Order(rift_arena::TeamOrder),
    Hold(u16),
    Type(char),
    OpenCraft,
    Craft(Recipe),
    Start,
    Edit(Field),
    Rename,
    ApplyName,
    DefaultRoom,
    DefaultServer,
    TouchMode(bool),
    ToggleSmartSelection,
    Performance,
    Guide,
    Back,
    Lobby,
    Restart,
    Language,
    Sound,
    Sensitivity(i8),
    BeltSlot(usize),
    SwapSlots(usize, usize),
}

#[derive(Resource)]
pub struct Options {
    language: Option<&'static str>,
    pub screenshot: Option<String>,
    skill: BotSkill,
    arena: Arena,
    start: Option<Kind>,
    room: String,
    server: String,
    ticks: u32,
    mute: bool,
    guide: bool,
    craft: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            screenshot: None,
            language: if cfg!(test) { Some("en") } else { None },
            skill: BotSkill::Normal,
            arena: Arena::default(),
            start: None,
            room: DEFAULT_ROOM.into(),
            server: DEFAULT_SERVER.into(),
            ticks: 0,
            mute: false,
            guide: false,
            craft: false,
        }
    }
}

impl Options {
    #[cfg(any(target_arch = "wasm32", target_os = "ios", target_os = "android"))]
    pub fn parse() -> Self {
        #[cfg(target_arch = "wasm32")]
        if let Some(window) = web_sys::window() {
            let loc = window.location();
            // A shared Workers link pre-fills the field. Joining still requires a click.
            if let Ok(hash) = loc.hash()
                && let Some(host) = hash.strip_prefix("#server=")
                && host.ends_with(".workers.dev")
                && host.len() <= 253
                && host.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
            {
                return Self { server: format!("wss://{host}"), ..Self::default() };
            }
            // The bundled LAN host serves both the game and its room sockets.
            if let Ok(host) = loc.host()
                && loc.protocol().as_deref() == Ok("http:")
                && host.ends_with(":8787")
                && loc.hostname().is_ok_and(|name| {
                    name == "localhost"
                        || name
                            .parse::<std::net::Ipv4Addr>()
                            .is_ok_and(|ip| ip.is_private() || ip.is_loopback())
                })
            {
                return Self { server: format!("ws://{host}"), ..Self::default() };
            }
        }
        Self::default()
    }

    #[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
    pub fn parse() -> Self {
        let mut args = std::env::args().skip(1);
        let mut options = Self::default();
        let usage = "farsiege [--map sunvault|breakwater|crags|fjord|caldera|spires|highlands|summit] [--bots off|easy|normal|hard]
         [--play | --join ROOM]
         [--server ws://127.0.0.1:8787] [--mute] [--guide] [--craft] [--screenshot PATH] [--ticks N]
         [--language en|fr|de|es|it|zh|pt|id|ja|pl|uk|pseudo] [--font-license | --help]";
        let invalid = |message: &str| -> ! {
            eprintln!("{message}\n{usage}");
            std::process::exit(2);
        };
        while let Some(arg) = args.next() {
            let mut value = || args.next().unwrap_or_else(|| invalid(&format!("Missing value for {arg}")));
            match arg.as_str() {
                "--language" => {
                    let tag = value();
                    options.language = Some(if tag == "pseudo" {
                        "pseudo"
                    } else {
                        crate::locale::supported(&tag).unwrap_or_else(|| invalid("Unsupported language"))
                    });
                }
                "--bots" => {
                    let name = value();
                    options.skill = BotSkill::ALL
                        .into_iter()
                        .find(|k| k.label() == name)
                        .unwrap_or_else(|| invalid("Unknown bot setting"));
                }
                "--map" => {
                    let name = value();
                    options.arena = Arena::ALL
                        .into_iter()
                        .find(|a| a.path() == name)
                        .unwrap_or_else(|| invalid(&format!("Unknown value for {arg}")));
                }
                "--play" => options.start = Some(Kind::Bots),
                "--join" => {
                    options.room = value().to_ascii_lowercase();
                    options.start = Some(Kind::Online);
                }
                "--server" => options.server = value(),
                "--mute" => options.mute = true,
                "--ticks" => {
                    options.ticks = value()
                        .parse::<u32>()
                        .unwrap_or_else(|_| invalid("Expected a whole number of ticks"))
                        .min(rift_arena::ROUND_TICKS)
                }
                "--screenshot" => options.screenshot = Some(value()),
                "--guide" => options.guide = true,
                "--craft" => {
                    options.start.get_or_insert(Kind::Bots);
                    options.craft = true;
                }
                "--font-license" => {
                    print!("{}", include_str!("../../../assets/fonts/OFL.txt"));
                    std::process::exit(0);
                }
                "--help" | "-h" => {
                    println!("{usage}");
                    std::process::exit(0);
                }
                _ => invalid(&format!("Unknown option {arg}")),
            }
        }
        options
    }
}

#[derive(Resource)]
pub struct Session {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub updater: crate::updater::Updater,
    #[cfg(target_arch = "wasm32")]
    pub desktop_download: Option<crate::desktop_download::DesktopDownload>,
    pub show_info: bool,
    pub lang: crate::locale::Texts,

    pub game: Game,
    pub page: Page,
    pub from: Page,
    pub kind: Kind,
    pub skill: BotSkill,
    pub arena: Arena,
    pub local: usize,
    pub connection: Option<usize>,
    pub input: Input,
    pub room: String,
    pub server: String,
    pub default_name: Option<PlayerName>,
    pub name_dialog: Option<NameDialog>,
    pub name_text: String,
    pub pending_name: Option<u32>,
    pub editing: Option<Field>,
    pub selected: bool,
    pub caret: usize,
    pub update_required: bool,
    pub notice: String,
    pub muted: bool,
    pub audio_available: bool,
    pub sensitivity: i8,
    pub belt: [Item; 9],
    default_belt: [Item; 9],
    pub list: bool,
    pub roster_page: usize,
    pub events: Vec<Event>,
    pub view: [Vec3; MAX_SLOTS],
    pub feed: VecDeque<(String, Team, f32)>,
    pub callout: (String, f32),
    pub attack: f32,
    pub hurt: f32,
    pub heal: f32,
    pub attacker_bearing: Option<f32>,
    pub confirm: f32,
    pub running_time: f32,
    pub film_camera: Option<(Vec3, Vec3, f32)>,
    pub click: bool,
    pub captured: bool,
    pub cursor: Option<Vec2>,
    pub touch: crate::touch::TouchPad,
    pub smart_action: bool,
    pub walk: f32,
    pub startup: f32,
    pub lobby_counts: crate::net::Lobby,
    pub performance: Option<Box<crate::performance::Performance>>,
    server_link: Option<Link>,
    history: VecDeque<Input>,
    elapsed: f32,
    taps: u16,
    skip_click: bool,
}

fn saved_belt(value: &str) -> Option<[Item; 9]> {
    let belt = serde_json::from_str::<[Item; 9]>(value).ok()?;
    Item::ALL.iter().all(|item| belt.contains(item)).then_some(belt)
}

fn weapon_layout(slot_two: Option<&str>) -> [Item; 9] {
    let mut belt = Item::ALL;
    if slot_two != Some("axe") {
        belt.swap(1, 2);
    }
    belt
}

impl Session {
    pub fn new(o: &Options) -> Self {
        // The default Flatpak deliberately has no audio socket. Flatpak sets
        // PULSE_SERVER when the user explicitly enables access for this launch.
        let audio_available = !cfg!(target_os = "linux")
            || std::env::var_os("FLATPAK_ID").is_none()
            || std::env::var_os("PULSE_SERVER").is_some();
        let language = o.language.unwrap_or_else(crate::locale::preferred);
        let default_belt = crate::preferences::load("belt")
            .as_deref()
            .and_then(saved_belt)
            .unwrap_or_else(|| weapon_layout(crate::preferences::load("slot2").as_deref()));
        let mut session = Self {
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            updater: if !cfg!(test) && o.screenshot.is_none() {
                crate::updater::Updater::start()
            } else {
                default()
            },
            #[cfg(target_arch = "wasm32")]
            desktop_download: crate::desktop_download::DesktopDownload::current(),
            show_info: false,
            lang: crate::locale::Texts::new(language),
            game: Game::on_map(o.arena),
            page: Page::Menu,
            from: Page::Menu,
            kind: o.start.unwrap_or(Kind::Bots),
            skill: o.skill,
            arena: o.arena,
            local: 0,
            connection: None,
            input: Input::default(),
            room: o.room.clone(),
            server: o.server.clone(),
            default_name: crate::preferences::load("name").and_then(|s| PlayerName::parse(&s)),
            name_text: String::new(),
            name_dialog: None,
            pending_name: None,
            editing: None,
            selected: false,
            caret: 0,
            update_required: false,
            notice: String::new(),
            muted: o.mute || !audio_available,
            audio_available,
            sensitivity: 5,
            default_belt,
            belt: default_belt,
            list: false,
            roster_page: 0,
            events: Vec::new(),
            view: [Vec3::ZERO; MAX_SLOTS],
            feed: VecDeque::new(),
            callout: (String::new(), 0.),
            attack: 0.,
            hurt: 0.,
            heal: 0.,
            attacker_bearing: None,
            confirm: 0.,
            running_time: 0.,
            film_camera: None,
            click: false,
            captured: false,
            cursor: None,
            touch: default(),
            smart_action: crate::preferences::load("smart-action").as_deref() != Some("off"),
            walk: 0.,
            startup: 0.,
            lobby_counts: default(),
            performance: None,
            server_link: None,
            history: VecDeque::new(),
            elapsed: 0.,
            taps: 0,
            skip_click: true,
        };
        session.touch.active = crate::touch::default_active();
        session.reset_view();
        if o.start.is_some() {
            session.start();
            if session.kind != Kind::Online {
                session.game.input(session.local, session.input);
                for _ in 0..o.ticks {
                    session.game.step();
                    session.game.take_events();
                }
                session.game.terrain.take_edits();
                session.reset_view();
            }
        }
        if o.craft && !o.guide && session.page == Page::Play {
            session.page = Page::Craft;
        }
        if o.guide && session.page != Page::Connecting {
            session.from = if session.page == Page::Play { Page::Pause } else { Page::Menu };
            session.page = Page::Guide;
        }
        session
    }

    pub fn on_map(&self) -> bool {
        matches!(self.page, Page::Play | Page::Pause | Page::Craft)
            || (self.page == Page::Guide && self.from == Page::Pause)
    }

    fn paused(&self) -> bool {
        self.on_map() && self.server_link.is_none() && !matches!(self.page, Page::Play | Page::Craft)
    }

    /// Menu flyovers use wall time. In a match, both animation phase and
    /// incremental effects must stop while the local simulation is paused.
    pub fn scene_time(&self, time: &Time) -> (f32, f32) {
        if self.film_camera.is_some() {
            return (self.running_time, 1. / 30.);
        }
        if !self.on_map() {
            return (time.elapsed_secs(), time.delta_secs());
        }
        (self.running_time, if self.paused() { 0. } else { time.delta_secs().min(0.125) })
    }

    pub fn slot(&self, item: Item) -> u8 {
        self.belt.iter().position(|&i| i == item).unwrap() as u8 + 1
    }

    pub fn me(&self) -> &rift_arena::Player {
        &self.game.state.players[self.local]
    }

    fn reset_view(&mut self) {
        if let Some(perf) = self.performance.as_deref_mut() {
            *perf = default();
        }
        self.touch.reset();
        self.roster_page = 0;
        if self.page == Page::Craft {
            self.page = Page::Play;
            self.skip_click = true;
        }
        for p in &self.game.state.players {
            self.view[p.id] = p.pos;
        }
        self.input = Input::facing(self.me());
        self.attack = 0.;
        self.hurt = 0.;
        self.heal = 0.;
        self.attacker_bearing = None;
        self.confirm = 0.;
        self.elapsed = 0.;
        self.taps = 0;
        self.walk = 0.;
        self.history.clear();
        self.feed.clear();
        self.callout = (String::new(), 0.);
        self.startup = 0.;
    }

    fn start(&mut self) {
        self.update_required = false;
        self.editing = None;
        self.notice.clear();
        self.local = 0;
        self.connection = None;
        if self.kind == Kind::Online {
            self.room = self.room.trim().to_ascii_lowercase();
            self.server = self.server.trim().to_ascii_lowercase();
            if let Some(host) = self.server.strip_prefix("https://") {
                self.server = format!("wss://{host}");
            } else if let Some(host) = self.server.strip_prefix("http://") {
                self.server = format!("ws://{host}");
            }
            if !valid_room(&self.room) {
                self.notice = self.lang.invalid_room().into();
                return;
            }
            if !valid_server(&self.server) {
                self.notice = self.lang.invalid_server().into();
                return;
            }
            self.server_link = Some(Link::start(&self.server, self.arena, &self.room, self.skill));
            self.page = Page::Connecting;
            self.startup = 0.;
            return;
        }
        self.game = Game::on_map(self.arena).with_skill(self.skill);
        self.game.join();
        if let Some(name) = self.default_name
            && self.name_conflicts(name)
        {
            self.open_name(NameDialog::Join, Some(name));
            self.notice = self.lang.name_taken().into();
            return;
        }
        self.game.state.players[0].custom_name = self.default_name;
        self.enter_game();
    }

    fn enter_game(&mut self) {
        self.page = Page::Play;
        self.skip_click = true;
        self.reset_view();
    }

    fn name_conflicts(&self, name: PlayerName) -> bool {
        self.game
            .state
            .players
            .iter()
            .any(|p| p.id != self.local && !p.vacant && p.name().eq_ignore_ascii_case(name.as_str()))
    }

    fn open_name(&mut self, dialog: NameDialog, name: Option<PlayerName>) {
        self.name_dialog = Some(dialog);
        self.name_text = name.map_or_else(String::new, |n| n.as_str().to_owned());
        self.action(Action::Edit(Field::Name));
    }

    fn apply_name(&mut self) {
        let Some(dialog) = self.name_dialog else { return };
        let name = PlayerName::parse(&self.name_text);
        if dialog == NameDialog::Default && (name.is_some() || self.name_text.is_empty()) {
            self.default_name = name;
            crate::preferences::save("name", &self.name_text);
        } else if let Some(name) = name {
            if let Some(id) = self.connection {
                let Some(seat) = self.game.state.seats[id] else { return };
                if self
                    .server_link
                    .as_ref()
                    .is_some_and(|link| link.submit(Input { name: Some(name), ..default() }))
                {
                    self.pending_name = Some(seat.name_revision);
                } else {
                    self.notice = self.lang.timeout().into();
                }
                return;
            }
            if self.name_conflicts(name) {
                self.notice = self.lang.name_taken().into();
                return;
            }
            self.game.state.players[self.local].custom_name = Some(name);
            if dialog == NameDialog::Join {
                self.enter_game();
            }
        } else {
            self.notice = self.lang.name_rules().into();
            return;
        }
        self.name_dialog = None;
    }

    fn lobby(&mut self) {
        self.name_dialog = None;
        self.pending_name = None;
        self.performance = None;
        self.server_link = None;
        self.game = Game::on_map(self.arena);
        self.belt = self.default_belt;
        self.page = Page::Menu;
        self.local = 0;
        self.connection = None;
        self.editing = None;
        self.notice.clear();
        self.reset_view();
    }

    pub const WAITING_NAMES: usize = 6;
    pub fn waiting_players(
        &self,
        team: Option<Team>,
    ) -> impl Iterator<Item = (usize, &rift_arena::Seat)> + Clone {
        self.game.state.seats.iter().enumerate().filter_map(move |(id, seat)| {
            let seat = seat.as_ref()?;
            let picked = seat.player.filter(|_| !seat.random).map(Team::of);
            (picked == team).then_some((id, seat))
        })
    }

    pub const ROSTER_ROWS: usize = 16;
    pub fn roster_pages(&self) -> usize {
        if self.page == Page::Teams {
            return [Some(Team::Tide), Some(Team::Flare), None]
                .into_iter()
                .map(|team| self.waiting_players(team).count().div_ceil(Self::WAITING_NAMES))
                .max()
                .unwrap_or(1)
                .max(1);
        }
        self.roster_rows().div_ceil(Self::ROSTER_ROWS)
    }
    pub fn roster_rows(&self) -> usize {
        Team::ALL
            .into_iter()
            .map(|t| self.game.state.players.iter().filter(|p| !p.vacant && p.team() == t).count())
            .max()
            .unwrap_or(0)
            .max(1)
    }

    fn select_item(&mut self, item: Item) {
        self.input.item = item;
        if self.touch.active && self.smart_action {
            self.touch.selection = crate::touch::Selection::Manual;
        }
    }

    fn action(&mut self, a: Action) {
        self.click = true;
        if let (Action::Type(ch), Some(field)) = (a, self.editing) {
            if ch == '<' {
                self.type_in_field(field, KeyCode::Backspace, "");
            } else {
                self.type_in_field(field, KeyCode::Space, &ch.to_string());
            }
            return;
        }
        self.editing = None;
        self.update_required = false;
        self.notice.clear();
        match a {
            Action::Choose(choice) => self.input.team = Some(choice),
            Action::Select(item) => self.select_item(item),
            Action::Order(task) => {
                self.input.order = Some(task);
                self.touch.roster = false;
            }
            Action::RosterPage => self.roster_page = (self.roster_page + 1) % self.roster_pages(),
            Action::Roster => self.touch.roster = !self.touch.roster,
            Action::Crouch => {
                self.touch.crouch = !self.touch.crouch;
                self.touch.keys ^= key::SNEAK;
            }
            Action::Hold(_) | Action::Type(_) => (),
            Action::Skill(skill) => self.skill = skill,
            Action::Arena(arena) => {
                if self.arena != arena {
                    self.arena = arena;
                    self.game = Game::on_map(arena);
                    self.reset_view();
                }
            }
            Action::Kind(k) => self.kind = k,
            Action::OpenCraft => {
                if self.page == Page::Play
                    && self.me().alive()
                    && self.game.state.countdown == 0
                    && self.game.state.ended.is_none()
                {
                    self.page = Page::Craft;
                }
            }
            Action::Craft(recipe) => {
                if self.page != Page::Craft || self.input.craft.is_some() {
                    return;
                }
                let p = self.me();
                if recipe.available(p) {
                    self.input.craft = Some(recipe);
                    if let Some(item) = recipe.item() {
                        self.select_item(item);
                    }
                } else if recipe.full(&p.pack) {
                    self.notice = if recipe.iron() > 0 {
                        self.lang.messages.already(self.lang.recipe(recipe)).to_string()
                    } else {
                        self.lang.messages.stack_full(self.lang.recipe(recipe)).to_string()
                    };
                } else if recipe.iron() > p.pack.iron {
                    self.notice = self.lang.messages.need_iron(recipe.iron() - p.pack.iron).to_string();
                } else {
                    self.notice = self.lang.messages.need_bricks(recipe.bricks() - p.bricks).to_string();
                }
            }
            #[cfg(target_arch = "wasm32")]
            Action::Download(installer) => installer.start(),
            Action::Info => self.show_info = !self.show_info,
            Action::Start => {
                self.show_info = false;
                self.start();
            }
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            Action::CheckUpdates => self.updater.check_again(),
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            Action::InstallUpdate => self.updater.install(),
            Action::Language => {
                self.lang.cycle();
            }
            Action::Performance => {
                self.performance = self.performance.is_none().then(default);
            }
            Action::ToggleSmartSelection => {
                self.smart_action = !self.smart_action;
                crate::preferences::save("smart-action", if self.smart_action { "on" } else { "off" });
                self.touch.selection = default();
                self.input.item = Item::Blade;
            }
            Action::TouchMode(active) => {
                self.touch.active = active;
                self.touch.pinned = true;
                self.touch.reset();
                self.roster_page = 0;
            }
            Action::Rename => {
                if self.page == Page::Menu {
                    self.open_name(NameDialog::Default, self.default_name);
                } else {
                    self.open_name(NameDialog::Match, self.me().custom_name);
                }
            }
            Action::ApplyName => {
                self.apply_name();
                if self.name_dialog.is_some() && self.pending_name.is_none() {
                    self.editing = Some(Field::Name);
                    self.selected = true;
                }
            }
            Action::Back if self.name_dialog.is_some() => {
                if self.name_dialog == Some(NameDialog::Join) {
                    self.lobby();
                }
                self.name_dialog = None;
            }
            Action::DefaultRoom => self.room = DEFAULT_ROOM.into(),
            Action::DefaultServer => self.server = DEFAULT_SERVER.into(),
            Action::Edit(field) => {
                self.caret = field.len(self);
                self.editing = Some(field);
                self.selected = true;
            }
            Action::Guide => {
                self.from = self.page;
                self.page = Page::Guide;
            }
            Action::Back => match self.page {
                Page::Pause | Page::Craft => {
                    self.page = Page::Play;
                    self.skip_click = true;
                }
                Page::Guide => self.page = self.from,
                Page::Connecting | Page::Teams => self.lobby(),
                Page::Play => self.page = Page::Pause,
                Page::Menu => self.show_info = false,
            },
            Action::Lobby => self.lobby(),
            Action::Sound if !self.audio_available => {
                self.notice = self.lang.no_flatpak_audio().into();
            }
            Action::Sound => self.muted = !self.muted,
            Action::BeltSlot(_) => {}
            Action::SwapSlots(from, to) => {
                self.belt.swap(from, to);
                if self.page == Page::Menu {
                    self.default_belt = self.belt;
                    crate::preferences::save("belt", &serde_json::to_string(&self.belt).unwrap());
                }
            }
            Action::Sensitivity(delta) => self.sensitivity = (self.sensitivity + delta).clamp(1, 10),
            Action::Restart if self.kind != Kind::Online => {
                self.belt = self.default_belt;
                self.game.restart();
                self.page = Page::Play;
                self.skip_click = true;
                self.reset_view();
            }
            Action::Restart => (),
        }
    }

    fn type_in_field(&mut self, field: Field, code: KeyCode, text: &str) {
        let value = match field {
            Field::Room => &mut self.room,
            Field::Server => &mut self.server,
            Field::Name => &mut self.name_text,
        };
        // All editors accept ASCII only, so cursor offsets are also byte offsets.
        let at = self.caret.min(value.len());
        self.caret = match code {
            KeyCode::Home => 0,
            KeyCode::End => value.len(),
            KeyCode::ArrowLeft if self.selected => 0,
            KeyCode::ArrowRight if self.selected => value.len(),
            KeyCode::ArrowLeft => at.saturating_sub(1),
            KeyCode::ArrowRight => (at + 1).min(value.len()),
            KeyCode::Backspace | KeyCode::Delete if self.selected => {
                value.clear();
                0
            }
            KeyCode::Backspace if at > 0 => {
                value.remove(at - 1);
                at - 1
            }
            KeyCode::Delete if at < value.len() => {
                value.remove(at);
                at
            }
            _ => {
                let mut pos = at;
                for ch in text.chars() {
                    let ch = if field == Field::Name { ch } else { ch.to_ascii_lowercase() };
                    if !field.accepts(ch) {
                        continue;
                    }
                    if self.selected {
                        value.clear();
                        pos = 0;
                        self.selected = false;
                    }
                    if value.len() < field.limit() {
                        value.insert(pos, ch);
                        pos += 1;
                    }
                }
                if pos == at && self.selected {
                    return;
                }
                pos
            }
        };
        self.selected = false;
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn paste(&mut self, field: Field, text: Option<String>) {
        let Some(text) = text else {
            self.notice = self.lang.no_text().into();
            return;
        };
        let text = text.trim();
        let limit = field.limit();
        let old = field.len(self);
        if text.is_empty()
            || text.len() + if self.selected { 0 } else { old } > limit
            || !text.chars().all(|ch| field.accepts(ch))
        {
            self.notice =
                if field == Field::Name { self.lang.name_rules() } else { self.lang.paste_address() }.into();
            return;
        }
        self.notice.clear();
        self.type_in_field(field, KeyCode::KeyV, text);
    }

    fn apply(&mut self, frame: Frame) {
        let new_round = self.game.state.round != frame.state.round;
        if new_round {
            self.belt = self.default_belt;
        }
        let first_welcome = self.connection.is_none() && frame.seat.is_some();
        let reset = frame.seat.is_some() || new_round;
        let old_alive = self.me().alive();
        let old_deaths = self.me().deaths;
        let old_local = self.local;
        let waiting = self.page == Page::Teams;
        self.connection = frame.seat.or(self.connection);
        if let Some(id) = self.connection {
            let seat = frame.state.seats[id];
            if let Some(player) = seat.and_then(|s| s.player) {
                self.local = player;
            }
            if seat.is_none_or(|s| s.player.is_none() || frame.state.countdown > 0) {
                self.page = Page::Teams;
            } else if waiting || first_welcome {
                self.page = Page::Play;
                self.skip_click = true;
            }
        }
        if reset {
            self.game.terrain = Terrain::on_map(frame.state.arena);
        }
        self.game.state = frame.state;
        if first_welcome
            && self.server_link.is_some()
            && let Some(name) = self.default_name
        {
            self.open_name(NameDialog::Join, Some(name));
            self.action(Action::ApplyName);
        }
        if let Some(revision) = self.pending_name
            && let Some(seat) = self.connection.and_then(|id| self.game.state.seats[id])
            && seat.name_revision != revision
        {
            self.pending_name = None;
            if seat.name_taken {
                self.action(Action::Edit(Field::Name));
                self.notice = self.lang.name_taken().into();
            } else {
                self.name_dialog = None;
                self.editing = None;
            }
        }
        // An early join can be assigned while its first name request is in flight.
        if self.name_dialog == Some(NameDialog::Join) && self.page == Page::Play {
            self.page = Page::Teams;
        }
        self.roster_page = self.roster_page.min(self.roster_pages() - 1);
        for edit in frame.edits {
            self.game.terrain.apply(edit);
        }
        self.game.terrain.take_edits();
        self.events.extend(frame.events);
        if reset || self.local != old_local || (waiting && self.page == Page::Play) {
            let seq = self.input.seq;
            self.reset_view();
            // The socket may still have commands in flight when an automatic rematch starts.
            self.input.seq = seq;
            return;
        }
        if self.page == Page::Teams || self.game.state.countdown > 0 {
            self.history.clear();
            return;
        }
        let ack = self.me().ack;
        self.history.retain(|i| i.seq > ack);
        // A slow frame can span the whole respawn timer.
        if self.me().alive() && (!old_alive || self.me().deaths > old_deaths) {
            self.respawn();
        } else {
            // Reapply only commands the authoritative state has not acknowledged.
            let carrying = self.game.state.carrying(self.local);
            let player = &mut self.game.state.players[self.local];
            for &input in &self.history {
                movement::advance(player, &self.game.terrain, input, carrying);
            }
        }
    }

    fn respawn(&mut self) {
        let seq = self.input.seq;
        self.input = Input { seq, ..Input::facing(self.me()) };
        self.view[self.local] = self.me().pos;
        self.history.clear();
        self.hurt = 0.;
        self.heal = 0.;
        self.attacker_bearing = None;
    }

    fn poll(&mut self, now: std::time::Duration) -> Result<(), Failure> {
        while let Some(link) = &self.server_link {
            let Some(frame) = link.try_frame()? else {
                break;
            };
            self.apply(frame);
            if let Some(perf) = &mut self.performance {
                perf.received(self.game.state.players[self.local].ack, now);
            }
        }
        if self.page == Page::Connecting && self.startup > 10. {
            return Err(Failure::Label(crate::locale::Texts::no_response));
        }
        Ok(())
    }

    fn notice_events(&mut self) {
        let m = &self.lang.messages;
        let players = &self.game.state.players;
        for e in &self.events {
            // Objective events identify a team, which may have no player with bots disabled.
            let team = Team::of(e.actor);
            let name = if e.actor == self.local {
                self.lang.you()
            } else {
                players.get(e.actor).map_or(team.name(), |p| p.name())
            };
            if e.actor == self.local
                && matches!(
                    e.kind,
                    Effect::Swing
                        | Effect::Mine
                        | Effect::Iron
                        | Effect::Place
                        | Effect::Launch
                        | Effect::Arrow
                        | Effect::Pour
                )
            {
                self.attack = 1.;
            }
            if e.kind == Effect::Damage {
                if e.target == Some(self.local) {
                    self.hurt = 1.;
                    self.attacker_bearing = players.get(e.actor).filter(|p| p.id != self.local).map(|p| {
                        let delta = p.pos - e.pos;
                        delta.z.atan2(delta.x)
                    });
                } else if e.actor == self.local {
                    self.confirm = 1.;
                }
            }
            let msg = match e.kind {
                Effect::Frag => {
                    let Some(victim) = e.target.and_then(|id| players.get(id)) else {
                        continue;
                    };
                    let victim = if victim.id == self.local { self.lang.victim() } else { victim.name() };
                    self.feed.push_front((format!("{name}  /  {victim}"), team, 4.));
                    None
                }
                Effect::Steal => Some(if e.actor == self.local {
                    m.you_stole(team.other().name()).to_string()
                } else {
                    m.stolen(name, team.other().name()).to_string()
                }),
                Effect::Return => Some(self.lang.returned().into()),
                Effect::Capture => Some(m.scores(team.name()).to_string()),
                Effect::Iron if e.actor == self.local => {
                    Some(if self.touch.active { self.lang.iron_touch() } else { self.lang.got_iron() }.into())
                }
                Effect::Craft(r) if e.actor == self.local => Some(if r.iron() > 0 {
                    m.equip(self.lang.recipe(r)).to_string()
                } else {
                    format!("{}   +8", self.lang.recipe(r))
                }),
                Effect::Save if e.actor == self.local => Some(self.lang.saved().into()),
                Effect::DiveHit(damage) if e.actor == self.local => Some(m.dive_hit(damage).to_string()),
                _ => None,
            };
            if let Some(text) = msg {
                self.callout = (text, 1.65);
            }
        }
        self.feed.truncate(3);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn control(
    mut game: ResMut<Session>,
    _main: bevy::ecs::system::NonSendMarker,
    #[cfg(target_os = "linux")] handles: Query<&bevy::window::RawHandleWrapper>,
    options: Res<Options>,
    spots: Res<Hotspots>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut text: MessageReader<KeyboardInput>,
    window: Single<(&Window, &mut CursorOptions)>,
) {
    let (window, mut cursor) = window.into_inner();
    let g = &mut *game;
    g.click = false;
    g.list = false;
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        g.updater.poll();
        if matches!(g.updater, crate::updater::Updater::Installing(..)) {
            text.clear();
            return;
        }
    }
    // Scripted captures must not respond to incidental keyboard or mouse events.
    if options.screenshot.is_some() {
        text.clear();
        return;
    }
    #[cfg(target_arch = "wasm32")]
    if (g.name_dialog.is_some() || g.page == Page::Menu && g.kind == Kind::Online)
        && g.pending_name.is_none()
        && crate::browser_fields::read(g)
    {
        g.action(if g.name_dialog.is_some() { Action::ApplyName } else { Action::Start });
        text.clear();
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    let clipboard = || {
        #[cfg(target_os = "linux")]
        {
            handles.single().ok().and_then(crate::clipboard::read)
        }
        #[cfg(not(target_os = "linux"))]
        crate::clipboard::read()
    };
    let mut sensitivity = None;
    if let Some(field) = g.editing
        && !cfg!(target_arch = "wasm32")
    {
        let command = keys.any_pressed([
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
        ]);
        #[cfg(not(target_arch = "wasm32"))]
        if command && keys.just_pressed(KeyCode::KeyV) {
            g.paste(field, clipboard());
        }
        for event in text.read().filter(|e| e.state.is_pressed()) {
            if command {
                if event.key_code == KeyCode::KeyA {
                    g.selected = true;
                }
            } else {
                g.type_in_field(field, event.key_code, event.text.as_deref().unwrap_or(""));
            }
        }
    } else if g.page == Page::Pause && g.name_dialog.is_none() {
        // The physical keys for + and - vary with the keyboard layout.
        for event in text.read().filter(|e| e.state.is_pressed() && !e.repeat) {
            match event.text.as_deref() {
                Some("+") | Some("=") => sensitivity = Some(Action::Sensitivity(1)),
                Some("-") => sensitivity = Some(Action::Sensitivity(-1)),
                _ => {}
            }
        }
    } else {
        text.clear();
    }
    let digit = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ]
    .iter()
    .position(|k| keys.just_pressed(*k));
    let was_crafting = g.page == Page::Craft;
    let esc = keys.just_pressed(KeyCode::Escape);
    let enter = keys.just_pressed(KeyCode::Enter);
    let click = (!g.touch.active || g.touch.pinned) && buttons.just_pressed(MouseButton::Left);
    let mut act = None;
    if let Some(action) = g.touch.action.take() {
        act = Some(action);
    } else if g.name_dialog.is_some() {
        if esc {
            act = Some(Action::Back);
        } else if click {
            act = g.cursor.and_then(|pos| spots.at(pos));
        } else if enter {
            act = Some(Action::ApplyName);
        }
    } else if esc {
        if g.editing.is_some() {
            g.editing = None;
        } else {
            act = Some(Action::Back);
        }
    } else if matches!(g.page, Page::Play | Page::Craft) && keys.just_pressed(KeyCode::KeyE) {
        act = Some(if was_crafting { Action::Back } else { Action::OpenCraft });
    } else if g.page != Page::Play && click {
        g.editing = None;
        if let Some(pos) = g.cursor {
            act = spots.at(pos);
        }
    } else if g.page == Page::Teams {
        if keys.just_pressed(KeyCode::PageDown) || scroll.delta.y < -0.01 {
            g.action(Action::RosterPage);
        } else if keys.just_pressed(KeyCode::PageUp) || scroll.delta.y > 0.01 {
            g.roster_page = (g.roster_page + g.roster_pages() - 1) % g.roster_pages();
        }
        act = digit
            .and_then(|i| [TeamChoice::Tide, TeamChoice::Flare, TeamChoice::Random].get(i).copied())
            .map(Action::Choose);
    } else if was_crafting {
        act = digit.and_then(|i| Recipe::ALL.get(i).copied()).map(Action::Craft);
        if enter {
            act = Some(Action::Back);
        }
    } else if cfg!(target_arch = "wasm32")
        && g.page == Page::Menu
        && g.kind == Kind::Online
        && keys.just_pressed(KeyCode::Tab)
    {
        #[cfg(target_arch = "wasm32")]
        crate::browser_fields::focus_room();
    } else if g.editing.is_some() && keys.just_pressed(KeyCode::Tab) {
        act = Some(Action::Edit(if g.editing == Some(Field::Room) { Field::Server } else { Field::Room }));
    } else if enter {
        act = match g.page {
            Page::Menu => Some(Action::Start),
            Page::Pause | Page::Guide => Some(Action::Back),
            _ => None,
        };
    } else if g.on_map() && g.editing.is_none() && keys.just_pressed(KeyCode::F3) {
        act = Some(Action::Performance);
    } else if keys.just_pressed(KeyCode::F1) {
        if g.page == Page::Play {
            g.page = Page::Pause;
        }
        if g.page != Page::Connecting {
            act = Some(if g.page == Page::Guide { Action::Back } else { Action::Guide });
        }
    } else if g.editing.is_none() && keys.just_pressed(KeyCode::KeyM) {
        act = Some(Action::Sound);
    } else if matches!(g.page, Page::Menu | Page::Pause)
        && g.editing.is_none()
        && keys.just_pressed(KeyCode::KeyT)
    {
        act = Some(Action::TouchMode(!g.touch.active));
    } else if g.page == Page::Pause {
        act = if keys.just_pressed(KeyCode::KeyN) {
            Some(Action::Rename)
        } else if keys.just_pressed(KeyCode::KeyR) && g.kind == Kind::Bots {
            Some(Action::Restart)
        } else if keys.just_pressed(KeyCode::KeyL) {
            Some(Action::Lobby)
        } else {
            sensitivity
        };
    } else if g.page == Page::Menu && g.editing.is_none() {
        if keys.just_pressed(KeyCode::KeyN) {
            act = Some(Action::Rename);
        }
        if keys.just_pressed(KeyCode::KeyI) {
            act = Some(Action::Info);
        }
        if keys.just_pressed(KeyCode::KeyL) {
            act = Some(Action::Language);
        }
        if keys.just_pressed(KeyCode::KeyB) {
            let i = BotSkill::ALL.iter().position(|k| *k == g.skill).unwrap();
            act = Some(Action::Skill(BotSkill::ALL[(i + 1) % BotSkill::ALL.len()]));
        }
        if keys.just_pressed(KeyCode::KeyV) {
            act = Some(Action::Arena(g.arena.other()));
        }
        if keys.just_pressed(KeyCode::Tab) {
            act = Some(Action::Kind(match g.kind {
                Kind::Bots => Kind::Online,
                Kind::Online => Kind::Bots,
            }));
        }
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if let Some(action) = act
        && (g.pending_name.is_none() || action == Action::Back && g.name_dialog == Some(NameDialog::Join))
    {
        g.action(action);
        if matches!(action, Action::Craft(_)) && g.input.craft.is_some() && !shift {
            g.action(Action::Back);
        }
    }
    if !window.focused && ((g.page == Page::Play && g.captured) || g.page == Page::Craft) {
        g.page = Page::Pause;
    }
    let capture = g.page == Page::Play && window.focused;
    if capture != g.captured {
        // Browsers require pointer lock in a user gesture and may deny it.
        // start.js handles the asynchronous result and Escape on that platform.
        let mouse = capture && !g.touch.active && !cfg!(target_arch = "wasm32");
        cursor.grab_mode = if mouse { CursorGrabMode::Locked } else { CursorGrabMode::None };
        cursor.visible = !mouse;
        g.captured = capture;
    }
    g.input.keys = 0;
    if g.page == Page::Play && !g.me().alive() {
        g.touch.selection = default();
        g.input = Input { seq: g.input.seq, ..Input::facing(g.me()) };
        g.taps = 0;
        g.list = keys.pressed(KeyCode::Tab);
        return;
    }
    if !capture {
        g.taps = 0;
        g.touch.roster = false;
        // Keeping Shift down while ordering more pieces also keeps the player
        // on the ladder or at the edge of a one-block bridge.
        if g.page == Page::Craft && window.focused && (shift || g.touch.crouch) {
            g.input.keys = key::SNEAK;
        }
        return;
    }
    let sensitivity = 0.0007 + 0.00027 * g.sensitivity as f32;
    g.input.keys |= g.touch.keys;
    g.taps |= g.touch.taps;
    if !g.skip_click {
        let delta = if g.touch.active { g.touch.look } else { motion.delta };
        g.input.yaw = (g.input.yaw + delta.x * sensitivity) % std::f32::consts::TAU;
        g.input.pitch = (g.input.pitch - delta.y * sensitivity).clamp(-1.56, 1.56);
    }
    g.list = keys.pressed(KeyCode::Tab) || g.touch.roster;
    if !was_crafting {
        if let Some(i) = digit {
            if g.list && i < 4 {
                g.action(Action::Order(rift_arena::TeamOrder::ALL[i]));
            } else {
                g.select_item(g.belt[i]);
            }
        }
        if g.list && g.roster_pages() > 1 {
            let pages = g.roster_pages();
            if scroll.delta.y < -0.01 || keys.just_pressed(KeyCode::PageDown) {
                g.roster_page = (g.roster_page + 1) % pages;
            } else if scroll.delta.y > 0.01 || keys.just_pressed(KeyCode::PageUp) {
                g.roster_page = (g.roster_page + pages - 1) % pages;
            }
        } else if scroll.delta.y.abs() > 0.01 {
            let slot = g.belt.iter().position(|&item| item == g.input.item).unwrap();
            let index = slot as i32 - scroll.delta.y.signum() as i32;
            g.select_item(g.belt[index.rem_euclid(g.belt.len() as i32) as usize]);
        }
    }
    for (code, bit) in [
        (KeyCode::KeyW, key::FORWARD),
        (KeyCode::KeyS, key::BACK),
        (KeyCode::KeyA, key::LEFT),
        (KeyCode::KeyD, key::RIGHT),
        (KeyCode::Space, key::JUMP),
    ] {
        if keys.pressed(code) {
            g.input.keys |= bit;
        }
    }
    if shift {
        g.input.keys |= key::SNEAK;
    } else if !g.input.held(key::SNEAK) && g.input.held(key::FORWARD | key::BACK | key::LEFT | key::RIGHT) {
        g.input.keys |= key::SPRINT;
    }
    if keys.just_pressed(KeyCode::Space) {
        g.taps |= key::JUMP;
    }
    if g.touch.active && g.smart_action {
        g.touch.selection.update(&g.game, g.local, &mut g.input, &mut g.taps);
    }
    let action_buttons = [MouseButton::Left, MouseButton::Right];
    let action_held = buttons.any_pressed(action_buttons);
    if g.skip_click {
        if !action_held {
            g.skip_click = false;
        }
    } else if !g.touch.active {
        if action_held {
            g.input.keys |= key::ACTION;
        }
        if buttons.any_just_pressed(action_buttons) {
            g.taps |= key::ACTION;
        }
    }
}

pub fn simulate(mut game: ResMut<Session>, time: Res<Time>, real: Res<Time<Real>>, options: Res<Options>) {
    let g = &mut *game;
    let dt = time.delta_secs().min(0.125);
    g.startup += dt;
    if g.page == Page::Menu && g.kind == Kind::Online && g.editing.is_none() {
        g.lobby_counts.update(&g.server, &g.room, dt);
    } else {
        g.lobby_counts = default();
    }
    g.events.clear();
    let previous_hp = g.me().hp;
    if let Err(error) = g.poll(real.elapsed()) {
        g.lobby();
        g.update_required = matches!(error, Failure::UpdateRequired);
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if g.update_required {
            g.show_info = true;
            g.updater.check_again();
        }
        g.notice = error.display(&g.lang);
        return;
    }
    if g.page == Page::Play
        && let Some(perf) = &mut g.performance
    {
        perf.frame(real.delta(), real.elapsed(), &g.game.state, g.kind == Kind::Online, &g.lang);
    }
    if g.page == Page::Teams {
        // Keep a pending connection alive without predicting movement for a bot.
        g.elapsed += dt;
        if options.screenshot.is_some()
            && g.connection.is_some_and(|id| g.game.state.seats[id].is_some_and(|s| s.player.is_none()))
            && g.input.seq == 0
        {
            g.input.team = Some(TeamChoice::Random);
        }
        if (g.input.team.is_some() || g.elapsed >= 12.)
            && let Some(link) = &g.server_link
            && link.submit(g.input)
        {
            g.input.seq += 1;
            g.input.team = None;
            g.elapsed = 0.;
        }
        return;
    }
    if !g.on_map() || g.paused() || (options.screenshot.is_some() && g.server_link.is_none()) {
        return;
    }
    g.running_time += dt;
    g.elapsed += dt;
    while g.elapsed >= DT {
        g.elapsed -= DT;
        g.input.seq = g.input.seq.wrapping_add(1);
        let input = Input { keys: g.input.keys | std::mem::take(&mut g.taps), ..g.input };
        // Keep the selected item through the release tick (in particular, bow release).
        if !input.held(key::ACTION) && g.touch.keys & key::ACTION == 0 {
            g.touch.selection.release();
        }
        if let Some(link) = &g.server_link {
            if link.submit(input) {
                if let Some(perf) = &mut g.performance {
                    perf.sent(input.seq, real.elapsed());
                }
                g.input.craft = None;
                g.input.order = None;
                if g.game.state.countdown > 0 {
                    continue;
                }
                g.history.push_back(input);
                if g.history.len() > 30 {
                    g.history.pop_front();
                }
                let carrying = g.game.state.carrying(g.local);
                movement::advance(&mut g.game.state.players[g.local], &g.game.terrain, input, carrying);
            }
        } else {
            let old = g.game.state.round;
            let alive = g.me().alive();
            g.game.input(g.local, input);
            g.input.craft = None;
            g.input.order = None;
            g.game.step();
            if g.game.state.round != old {
                g.belt = g.default_belt;
                g.reset_view();
            }
            if !alive && g.me().alive() {
                g.respawn();
            }
            g.game.terrain.take_edits();
            g.events.extend(g.game.take_events());
        }
    }
    if g.page == Page::Craft && (!g.me().alive() || g.game.state.ended.is_some()) {
        g.action(Action::Back);
    }
    for p in &g.game.state.players {
        let view = &mut g.view[p.id];
        let rate = if p.id == g.local {
            48.
        } else if g.kind == Kind::Online {
            17.
        } else {
            29.
        };
        *view = if view.distance_squared(p.pos) > 10. {
            p.pos
        } else {
            view.lerp(p.pos, 1. - (-dt * rate).exp())
        };
    }
    if g.me().grounded {
        g.walk += dt * g.me().vel.with_y(0.).length() * 1.65;
    }
    g.attack = (g.attack - dt * 3.9).max(0.);
    g.hurt = (g.hurt - dt * 2.8).max(0.);
    let gained = g.me().hp - previous_hp;
    g.heal = if previous_hp > 0 && (1..=rift_arena::HP / 20).contains(&gained) {
        1.
    } else if gained < 0 {
        0.
    } else {
        (g.heal - dt * 2.5).max(0.)
    };
    g.confirm = (g.confirm - dt * 4.2).max(0.);
    g.callout.1 -= dt;
    for (_, _, t) in &mut g.feed {
        *t -= dt;
    }
    g.feed.retain(|(_, _, t)| *t > 0.);
    g.notice_events();
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod frame_times;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::Drill;
    use rift_arena::world::Block;

    #[test]
    fn only_a_new_name_response_closes_the_join_prompt() {
        let mut s = Session::new(&Options::default());
        let mut server = Game::new();
        server.state.seats[0] = Some(rift_arena::Seat::default());
        s.apply(server.welcome(0));
        s.default_name = PlayerName::parse("Ace");
        s.open_name(NameDialog::Join, s.default_name);
        s.pending_name = Some(0);
        s.apply(server.frame());
        assert_eq!(s.pending_name, Some(0));
        let seat = server.state.seats[0].as_mut().unwrap();
        seat.name_revision = 1;
        seat.name_taken = true;
        s.apply(server.frame());
        assert!(s.name_dialog == Some(NameDialog::Join) && s.editing == Some(Field::Name));
        assert_eq!(s.notice, s.lang.name_taken());
        s.pending_name = Some(1);
        s.apply(server.frame());
        assert_eq!(s.pending_name, Some(1));
        let id = server.join().unwrap();
        let name = PlayerName::parse("Ace2");
        server.state.players[id].custom_name = name;
        server.state.seats[0] =
            Some(rift_arena::Seat { name, name_revision: 2, player: Some(id), ..default() });
        s.apply(server.frame());
        assert!(s.page == Page::Play && s.name_dialog.is_none() && s.pending_name.is_none());
        assert_eq!(s.me().name(), "Ace2");
        assert_eq!(s.default_name, PlayerName::parse("Ace"));
    }

    #[test]
    fn name_collision_and_pause_edits_leave_the_default_intact() {
        let mut s = Session::new(&Options::default());
        s.default_name = PlayerName::parse("bOT-2");
        s.kind = Kind::Bots;
        s.skill = BotSkill::Normal;
        s.start();
        assert!(s.name_dialog == Some(NameDialog::Join));
        s.type_in_field(Field::Name, KeyCode::KeyA, "Ace_42");
        s.action(Action::ApplyName);
        assert!(s.page == Page::Play);
        assert_eq!(s.me().name(), "Ace_42");
        s.action(Action::Back);
        s.action(Action::Rename);
        s.type_in_field(Field::Name, KeyCode::KeyA, "bot-5");
        s.action(Action::ApplyName);
        assert!(s.name_dialog == Some(NameDialog::Match));
        assert_eq!(s.me().name(), "Ace_42");
        s.action(Action::Edit(Field::Name));
        s.paste(Field::Name, Some("Pilot-X".into()));
        s.action(Action::ApplyName);
        assert!(s.page == Page::Pause && s.name_dialog.is_none());
        assert_eq!(s.me().name(), "Pilot-X");
        s.action(Action::Lobby);
        s.skill = BotSkill::Off;
        s.start();
        assert_eq!(s.me().name(), "bOT-2");
    }

    #[test]
    fn lobby_replaces_selected_room_and_server_text() {
        let mut s = Session::new(&Options::default());
        s.action(Action::Kind(Kind::Online));
        assert_eq!(s.room, "public");
        s.action(Action::Edit(Field::Room));
        s.type_in_field(Field::Room, KeyCode::KeyA, "A-B/??42");
        assert_eq!(s.room, "a-b42");
        s.action(Action::Edit(Field::Server));
        s.type_in_field(Field::Server, KeyCode::KeyW, "WS://localhost:8787");
        assert_eq!(s.server, "ws://localhost:8787");
        s.action(Action::Edit(Field::Server));
        s.type_in_field(Field::Server, KeyCode::Backspace, "");
        s.action(Action::Start);
        assert!(s.server_link.is_none() && s.page == Page::Menu && !s.notice.is_empty());
    }

    #[test]
    fn lobby_defaults_reset_only_the_selected_field() {
        let mut s = Session::new(&Options::default());
        s.action(Action::Kind(Kind::Online));
        s.room = "friends".into();
        s.server = "ws://localhost:8787".into();
        s.action(Action::DefaultRoom);
        assert_eq!(s.room, "public");
        assert_eq!(s.server, "ws://localhost:8787");
        s.room = "friends".into();
        s.action(Action::DefaultServer);
        assert_eq!(s.room, "friends");
        assert_eq!(s.server, DEFAULT_SERVER);
    }

    #[test]
    fn paste_replace_edit_and_restore_server() {
        let mut s = Session::new(&Options::default());
        assert_eq!(s.server, DEFAULT_SERVER);
        s.action(Action::Kind(Kind::Online));
        s.action(Action::Edit(Field::Server));
        s.paste(Field::Server, Some("  WS://LOCALHOST:8788\n".into()));
        assert_eq!(s.server, "ws://localhost:8788");
        s.type_in_field(Field::Server, KeyCode::ArrowLeft, "");
        s.type_in_field(Field::Server, KeyCode::Delete, "");
        s.paste(Field::Server, Some("7".into()));
        assert_eq!(s.server, "ws://localhost:8787");
        s.action(Action::Edit(Field::Server));
        s.paste(Field::Server, Some("bad address".into()));
        assert_eq!(s.server, "ws://localhost:8787");
        s.action(Action::DefaultServer);
        assert_eq!(s.server, DEFAULT_SERVER);
    }

    #[test]
    fn one_flag_event_uses_each_clients_language_and_perspective() {
        let event = Event { kind: Effect::Steal, pos: Vec3::ZERO, actor: 0, target: None };
        let mut french = Session::new(&Options { language: Some("fr"), ..default() });
        let mut german = Session::new(&Options { language: Some("de"), ..default() });
        german.local = 1;
        for player in [&mut french, &mut german] {
            player.events.push(event);
            player.notice_events();
        }
        assert_eq!(french.callout.0, "Tu as volé le drapeau de Flare");
        assert_eq!(
            german.callout.0,
            format!("{} hat die Flagge von Flare erobert", german.game.state.players[0].name())
        );
    }

    #[test]
    fn a_respawn_between_rendered_frames_resets_prediction_and_aim() {
        let mut session = Session::new(&Options::default());
        let mut server = Game::new();
        let id = server.join().unwrap();
        server.state.seats[id] = Some(rift_arena::Seat { player: Some(id), required: false, ..default() });
        session.apply(server.welcome(id));
        session.input.pitch = -1.5;
        session.input.seq = 20;
        session.history.push_back(session.input);
        server.state.players[id].deaths += 1;
        session.apply(server.frame());
        assert_eq!(session.input.seq, 20);
        assert_eq!(session.input.pitch, session.me().pitch);
        assert!(session.history.is_empty());
        assert_eq!(session.view[id], session.me().pos);
    }

    #[test]
    fn picker_tracks_the_server_assignment_without_losing_map_edits() {
        let mut session = Session::new(&Options::default());
        let mut server = Game::new();
        let at = ivec3(-35, 9, -5);
        server.terrain.set(at, Block::Air);
        server.state.seats[0] = Some(rift_arena::Seat { player: None, required: true, ..default() });
        server.state.countdown = 1;
        session.apply(server.welcome(0));
        server.step();
        session.apply(server.frame());
        assert!(session.page == Page::Teams);
        let player = server.join_on(Team::Flare).unwrap();
        server.state.seats[0].as_mut().unwrap().player = Some(player);
        session.apply(server.frame());
        assert!(session.page == Page::Play);
        assert_eq!(session.local, player);
        assert_eq!(session.input.yaw, server.state.players[player].yaw);
        assert_eq!(session.game.terrain.get(at), Block::Air);
    }

    #[test]
    fn joining_mid_match_and_restarting_reconcile_inputs_and_blocks() {
        let mut session = Session::new(&Options::default());
        let mut server = Game::new();
        server.join();
        let id = server.join().unwrap();
        let at = ivec3(-35, 9, -5);
        server.terrain.set(at, Block::Air);
        server.state.seats[id] = Some(rift_arena::Seat { player: Some(id), required: false, ..default() });
        session.apply(server.welcome(id));
        assert_eq!(session.local, id);
        assert_eq!(session.game.terrain.get(at), Block::Air);
        let mut input = Input { seq: 40, keys: key::FORWARD, ..Input::facing(session.me()) };
        assert!(server.input(id, input));
        session.history.push_back(input);
        input.seq += 1;
        session.input = input;
        session.history.push_back(input);
        server.step();
        session.apply(server.frame());
        assert_eq!(session.history.len(), 1);
        assert_eq!(session.history.front().unwrap().seq, 41);
        assert!(session.me().pos.x < server.state.players[id].pos.x);
        server.restart();
        assert!(server.input(id, input));
        server.step();
        session.apply(server.frame());
        assert_eq!(session.input.seq, 41);
        assert!(session.history.is_empty());
        assert_eq!(session.game.terrain.get(at), Block::Iron);
        session.input.seq += 1;
        assert!(server.input(id, session.input));
    }

    #[test]
    fn offline_without_bots_plays_a_regular_solo_round() {
        let mut session = Session::new(&Options::default());
        session.action(Action::Skill(BotSkill::Off));
        session.action(Action::Start);
        session.game.step();
        assert!(!session.game.state.practice);
        assert!(session.me().human());
        assert_eq!(session.game.state.players.iter().filter(|p| p.alive()).count(), 1);
        assert!(session.game.state.players.iter().all(|p| !p.bot));
    }

    #[test]
    fn large_maps_keep_all_pilots_and_return_to_classic_size() {
        let mut session = Session::new(&Options::default());
        session.action(Action::Arena(Arena::Summit));
        session.action(Action::Start);
        assert_eq!(session.game.state.players.len(), 128);
        assert_eq!(session.view[127], Arena::Summit.spawn(127));
        assert_eq!(session.roster_pages(), 4);
        session.action(Action::RosterPage);
        assert_eq!(session.roster_page, 1);
        session.action(Action::Lobby);
        session.action(Action::Arena(Arena::Sunvault));
        assert_eq!(session.game.state.players.len(), 8);
        assert_eq!(session.roster_page, 0);
    }

    fn input_app(options: Options) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(Session::new(&options))
            .insert_resource(options)
            .init_resource::<Hotspots>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Time>()
            .init_resource::<Time<Real>>()
            .add_message::<KeyboardInput>()
            .add_systems(Update, (control, simulate).chain());
        let window =
            app.world_mut().spawn((Window { focused: true, ..default() }, CursorOptions::default())).id();
        (app, window)
    }

    fn setup_fixture(app: &mut App, drill: Drill) {
        let mut g = app.world_mut().resource_mut::<Session>();
        g.game = drill.begin(g.arena);
        g.reset_view();
    }

    #[test]
    fn lobby_shortcuts_toggle_touch_and_leave_name_input_alone() {
        let (mut app, _) = input_app(Options::default());
        let tap = |app: &mut App, code| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(code);
            app.update();
        };
        tap(&mut app, KeyCode::KeyT);
        assert!(app.world().resource::<Session>().touch.active);
        tap(&mut app, KeyCode::KeyT);
        tap(&mut app, KeyCode::KeyI);
        tap(&mut app, KeyCode::KeyN);
        tap(&mut app, KeyCode::KeyT);
        let g = app.world().resource::<Session>();
        assert!(g.show_info && !g.touch.active && g.name_dialog == Some(NameDialog::Default));
    }

    #[test]
    fn diagnostics_are_opt_in_and_cleared_on_leaving() {
        let (mut app, _) = input_app(Options { start: Some(Kind::Bots), ..default() });
        assert!(app.world().resource::<Session>().performance.is_none());
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F3);
        app.update();
        let mut g = app.world_mut().resource_mut::<Session>();
        assert!(g.performance.is_some());
        g.action(Action::Performance);
        assert!(g.performance.is_none());
        g.action(Action::Performance);
        g.action(Action::Lobby);
        assert!(g.performance.is_none());
    }

    #[test]
    fn movement_sprints_unless_crouching() {
        let (mut app, _) = input_app(Options { start: Some(Kind::Bots), ..default() });
        let mut frame = |keys: &[KeyCode], touch| {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.reset_all();
            for &code in keys {
                keyboard.press(code);
            }
            app.world_mut().resource_mut::<Session>().touch.keys = touch;
            app.update();
            app.world().resource::<Session>().input.keys
        };
        assert_eq!(frame(&[], 0), 0);
        assert_eq!(frame(&[KeyCode::KeyW], 0), key::FORWARD | key::SPRINT);
        for shift in [KeyCode::ShiftLeft, KeyCode::ShiftRight] {
            assert_eq!(frame(&[KeyCode::KeyW, shift], 0), key::FORWARD | key::SNEAK);
        }
        assert_eq!(frame(&[], key::LEFT), key::LEFT | key::SPRINT);
        assert_eq!(frame(&[], key::LEFT | key::SNEAK), key::LEFT | key::SNEAK);
    }

    #[test]
    fn falling_during_respawn_ignores_mouse_and_keyboard_input() {
        let (mut app, _) = input_app(Options { start: Some(Kind::Bots), ..default() });
        let mut g = app.world_mut().resource_mut::<Session>();
        let p = &mut g.game.state.players[0];
        p.pos.y = -5.;
        p.vel.y = -12.;
        let aim = p.dir();
        let step = |app: &mut App| {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(34));
            app.update();
        };
        step(&mut app);
        let y = app.world().resource::<Session>().me().pos.y;
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::splat(90.);
        step(&mut app);
        let g = app.world().resource::<Session>();
        assert_eq!(g.me().respawn, rift_arena::SPAWN_DELAY - 1);
        assert!(g.me().pos.y < y);
        assert_eq!(g.me().dir(), aim);
        assert_eq!(g.input.keys, 0);
        assert_eq!(g.input.yaw, g.me().yaw);
    }

    #[test]
    fn scene_time_freezes_in_pause_and_guide_then_resumes_without_catching_up() {
        let (mut app, _) = input_app(Options { start: Some(Kind::Bots), ..default() });
        let step = |app: &mut App, millis| {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(millis));
            app.update();
            app.world().resource::<Session>().scene_time(app.world().resource::<Time>())
        };
        let (before, _) = step(&mut app, 50);
        assert!(before > 0.);
        for action in [Action::Back, Action::Guide, Action::Back] {
            app.world_mut().resource_mut::<Session>().action(action);
            assert_eq!(step(&mut app, 1000), (before, 0.));
        }
        app.world_mut().resource_mut::<Session>().action(Action::Back);
        let (after, dt) = step(&mut app, 20);
        assert_eq!(dt, 0.02);
        assert_eq!(after, before + dt);
    }

    #[test]
    fn scripted_capture_keeps_the_requested_map_and_tick() {
        let options = Options {
            start: Some(Kind::Bots),
            arena: Arena::Breakwater,
            ticks: 29,
            screenshot: Some("test.png".into()),
            ..default()
        };
        let (mut app, _) = input_app(options);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyT);
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(100));
        app.update();
        let g = app.world().resource::<Session>();
        assert_eq!(g.game.state.tick, 29);
        assert_eq!(g.game.state.arena, Arena::Breakwater);
        assert!(!g.captured);
    }

    #[test]
    fn temporary_inventory_ends_with_the_match() {
        let mut g = Session::new(&Options { start: Some(Kind::Bots), ..default() });
        let saved = g.default_belt;
        for exit in [Action::Restart, Action::Lobby] {
            g.page = Page::Pause;
            g.action(Action::SwapSlots(0, 8));
            assert_eq!(g.belt[8], saved[0]);
            assert_eq!(g.default_belt, saved);
            g.action(exit);
            assert_eq!(g.belt, saved);
        }
    }

    #[test]
    fn saved_inventory_requires_every_item_once() {
        let mut belt = Item::ALL;
        belt.reverse();
        assert_eq!(saved_belt(&serde_json::to_string(&belt).unwrap()), Some(belt));
        belt[0] = belt[1];
        assert_eq!(saved_belt(&serde_json::to_string(&belt).unwrap()), None);
        assert_eq!(saved_belt("[]"), None);
    }

    #[test]
    fn bevy_controls_capture_the_mouse_bridge_pause_and_keep_a_short_click() {
        for button in [MouseButton::Left, MouseButton::Right] {
            check_gameplay_button(button);
        }
    }

    fn check_gameplay_button(button: MouseButton) {
        use std::time::Duration;
        let (mut app, window) = input_app(Options::default());
        let step = |app: &mut App, millis: u64| {
            app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(millis));
            app.update();
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
            app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
        };
        let tap = |app: &mut App, code: KeyCode| {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(code);
            step(app, 34);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(code);
        };

        tap(&mut app, KeyCode::KeyV);
        tap(&mut app, KeyCode::Digit1);
        tap(&mut app, KeyCode::Tab);
        tap(&mut app, KeyCode::Tab);
        tap(&mut app, KeyCode::Enter);
        {
            let g = app.world().resource::<Session>();
            assert!(g.page == Page::Play && g.kind == Kind::Bots);
            assert_eq!(g.game.state.arena, Arena::Breakwater);
            let cursor = app.world().get::<CursorOptions>(window).unwrap();
            assert!(!cursor.visible && cursor.grab_mode == CursorGrabMode::Locked);
        }
        setup_fixture(&mut app, Drill::Bridge);
        step(&mut app, 34);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyW);
        keys.press(KeyCode::ShiftLeft);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(button);
        for _ in 0..110 {
            step(&mut app, 34);
        }
        assert!(Drill::Bridge.complete(&app.world().resource::<Session>().game, &[]));
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
        tap(&mut app, KeyCode::Escape);
        let tick = app.world().resource::<Session>().game.state.tick;
        step(&mut app, 100);
        assert!(app.world().get::<CursorOptions>(window).unwrap().visible);
        assert_eq!(app.world().resource::<Session>().game.state.tick, tick);
        tap(&mut app, KeyCode::Enter);
        setup_fixture(&mut app, Drill::Cannon);
        app.world_mut().resource_mut::<Session>().belt = weapon_layout(None);
        tap(&mut app, KeyCode::Digit3);
        assert_eq!(app.world().resource::<Session>().input.item, Item::Axe);
        tap(&mut app, KeyCode::Digit2);
        assert_eq!(app.world().resource::<Session>().input.item, Item::Bow);
        tap(&mut app, KeyCode::Digit6);
        // A brief click between ticks still fires the fixed gun.
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(button);
        step(&mut app, 2);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(button);
        step(&mut app, 2);
        step(&mut app, 34);
        assert!(app.world().resource::<Session>().game.state.cannons.iter().any(|gun| gun.reload > 0));
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        step(&mut app, 34);
        assert!(app.world().resource::<Session>().page == Page::Pause);
        assert!(app.world().get::<CursorOptions>(window).unwrap().visible);
    }

    #[test]
    fn bevy_crafting_hotkeys_use_one_recipe_then_restore_the_world_controls() {
        let o = Options { start: Some(Kind::Bots), ..default() };
        let (mut app, window) = input_app(o);
        setup_fixture(&mut app, Drill::Gear);
        let step = |app: &mut App, key: Option<KeyCode>| {
            if let Some(key) = key {
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
            }
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(34));
            app.update();
            if let Some(key) = key {
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
            }
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
            app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
        };
        step(&mut app, Some(KeyCode::KeyE));
        let tick = app.world().resource::<Session>().game.state.tick;
        assert!(app.world().get::<CursorOptions>(window).unwrap().visible);
        step(&mut app, Some(KeyCode::Digit1));
        let g = app.world().resource::<Session>();
        assert!(g.game.state.tick > tick && g.page == Page::Craft);
        assert!(g.notice.contains("6 more iron"));
        step(&mut app, Some(KeyCode::Escape));
        assert!(app.world().resource::<Session>().captured);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        for _ in 0..110 {
            step(&mut app, None);
        }
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Left);
        assert_eq!(app.world().resource::<Session>().me().pack.iron, 6);
        step(&mut app, Some(KeyCode::KeyE));
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ShiftLeft);
        step(&mut app, Some(KeyCode::Digit1));
        assert!(app.world().resource::<Session>().page == Page::Craft);
        step(&mut app, Some(KeyCode::Digit4));
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::ShiftLeft);
        step(&mut app, Some(KeyCode::Digit5));
        step(&mut app, None);
        let g = app.world().resource::<Session>();
        assert!(g.page == Page::Play && g.captured);
        assert!(g.me().pack.plate);
        assert_eq!(g.me().pack.iron, 0);
        assert_eq!(g.me().pack.ladders, 8);
        assert_eq!(g.me().pack.stairs, 8);
        assert_eq!(g.me().bricks, 52);
        assert_eq!(g.me().item, Item::Stair);
        for (code, item) in
            [(KeyCode::Digit7, Item::Ladder), (KeyCode::Digit8, Item::Stair), (KeyCode::Digit9, Item::Button)]
        {
            step(&mut app, Some(code));
            assert_eq!(app.world().resource::<Session>().me().item, item);
        }
        app.world_mut().resource_mut::<AccumulatedMouseScroll>().delta.y = -1.;
        step(&mut app, None);
        assert_eq!(app.world().resource::<Session>().me().item, Item::Blade);
        for (saved, second, third) in [(None, Item::Bow, Item::Axe), (Some("axe"), Item::Axe, Item::Bow)] {
            app.world_mut().resource_mut::<Session>().belt = weapon_layout(saved);
            for expected in [second, third, Item::Brick] {
                step(&mut app, None);
                assert_eq!(app.world().resource::<Session>().me().item, expected);
            }
            app.world_mut().resource_mut::<AccumulatedMouseScroll>().delta.y = 0.;
            step(&mut app, Some(KeyCode::Digit1));
            app.world_mut().resource_mut::<AccumulatedMouseScroll>().delta.y = -1.;
        }
    }

    #[test]
    fn crafting_more_rungs_with_shift_keeps_a_climber_on_the_wall() {
        let (mut app, _) = input_app(Options { start: Some(Kind::Bots), ..default() });
        setup_fixture(&mut app, Drill::Ladder);
        let step = |app: &mut App, keys: &[KeyCode], placing: bool, frames: usize| {
            let mut k = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            k.reset_all();
            for &key in keys {
                k.press(key);
            }
            let mut m = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            m.reset_all();
            if placing {
                m.press(MouseButton::Left);
            }
            for _ in 0..frames {
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(34));
                app.update();
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
                app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
            }
        };
        use KeyCode::*;
        step(&mut app, &[KeyE], false, 1);
        step(&mut app, &[Digit4], false, 1);
        step(&mut app, &[], true, 28);
        step(&mut app, &[KeyW], false, 22);
        let y = app.world().resource::<Session>().me().pos.y;
        assert!(y > 10.);
        step(&mut app, &[ShiftLeft, KeyE], false, 12);
        step(&mut app, &[ShiftLeft, Digit4], false, 13);
        let g = app.world().resource::<Session>();
        assert!(g.page == Page::Craft);
        assert_eq!(g.me().pos.y, y);
        assert_eq!(g.me().pack.ladders, 10);
        step(&mut app, &[KeyE, KeyW], false, 40);
        assert!(Drill::Ladder.complete(&app.world().resource::<Session>().game, &[]));
    }

    #[test]
    fn a_player_can_build_and_dive_with_keyboard_and_mouse() {
        use KeyCode::*;
        use MouseButton::Left;

        // Drive the Bevy controls independently of the demonstration's Input script.
        for frame_ms in [8, 17, 34] {
            let (mut app, _) = input_app(Options { start: Some(Kind::Bots), ..default() });
            setup_fixture(&mut app, Drill::Skyway);
            let frame = |app: &mut App, keys: &[KeyCode], button: Option<MouseButton>, dy: f32| {
                let mut k = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                k.reset_all();
                for &key in keys {
                    k.press(key);
                }
                let mut m = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
                m.reset_all();
                if let Some(b) = button {
                    m.press(b);
                }
                app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = vec2(0., dy);
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(frame_ms));
                app.update();
            };
            frame(&mut app, &[KeyE], None, 0.);
            frame(&mut app, &[Digit5], None, 0.);
            let mut bricks = false;
            let mut dropped = false;
            for _ in 0..8000 / frame_ms {
                let g = app.world().resource::<Session>();
                if g.game.terrain.get(ivec3(3, 22, 0)) == Block::Tide {
                    dropped = true;
                    break;
                }
                if !bricks && (g.me().pos.y >= 22.95 || g.game.terrain.get(ivec3(-1, 22, 0)).solid()) {
                    bricks = true;
                    frame(&mut app, &[ShiftLeft, KeyW, Digit4], Some(Left), 0.);
                } else {
                    frame(&mut app, &[ShiftLeft, KeyW], Some(Left), 0.);
                }
            }
            assert!(dropped && bricks, "failed to extend the high bridge at {frame_ms} ms");
            frame(&mut app, &[KeyW, Digit5], None, 450.);
            for _ in 0..2000 / frame_ms {
                let p = app.world().resource::<Session>().me();
                if p.pos.y < 12. {
                    break;
                }
                let walk = p.pos.x < 6.7;
                frame(&mut app, if walk { &[KeyW] } else { &[] }, None, 0.);
            }
            frame(&mut app, &[], Some(Left), 0.);
            for _ in 0..240 / frame_ms {
                frame(&mut app, &[], None, 0.);
            }
            assert!(app.world().resource::<Session>().me().dive > 0);
            frame(&mut app, &[Digit1], None, -635.);
            frame(&mut app, &[], Some(Left), 0.);
            for _ in 0..5 {
                frame(&mut app, &[], None, 0.);
            }
            let g = app.world().resource::<Session>();
            assert_eq!(g.me().hp, 100);
            assert_eq!(g.game.state.players[1].hp, 63);
            assert!(g.callout.0.contains("37 damage"));
        }
    }

    #[test]
    fn switching_maps_resets_the_roster() {
        let mut s = Session::new(&Options::default());
        s.action(Action::Skill(BotSkill::Off));
        s.action(Action::Start);
        assert!(s.game.state.players.iter().all(|p| !p.bot));
        s.action(Action::Back);
        s.action(Action::Guide);
        assert!(s.on_map());
        s.action(Action::Back);
        s.action(Action::Lobby);
        s.action(Action::Kind(Kind::Bots));
        s.action(Action::Skill(BotSkill::Normal));
        s.action(Action::Arena(Arena::Breakwater));
        s.action(Action::Start);
        assert_eq!(s.game.state.arena, Arena::Breakwater);
        assert_eq!(s.game.state.players.iter().filter(|p| p.bot).count(), rift_arena::SLOTS - 1);
        assert!(!s.me().bot);
    }
}
