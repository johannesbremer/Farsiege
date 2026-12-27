//! Riftward's fixed-step rules. No Bevy, networking, random host imports, or wall clock here.
mod arsenal;
mod bots;
#[cfg(test)]
mod contract;
pub mod crafting;
mod game;
mod map;
pub mod movement;
pub mod world;

pub use arsenal::{CANNON_GRAVITY, cannon_launch, construction, placement, targeting};
pub use crafting::{Pack, Recipe};
pub use game::Game;
use glam::{IVec3, Vec3, vec3};
use serde::{Deserialize, Serialize};
use world::{Block, Edit, spawn};

/// A socket may only join a room with this wire format and base terrain.
pub const PROTOCOL_VERSION: u32 = 5;
pub const HZ: u32 = 30;
pub const DT: f32 = 1. / HZ as f32;
pub const SLOTS: usize = 8;
pub const ROUND_TICKS: u32 = HZ * 8 * 60;
pub const RESET_TICKS: u32 = HZ * 10;
pub const CORE_CAPACITY: u16 = 1800;
pub const FLAG_LIMIT: u16 = 3;
pub const HP: i16 = 100;
pub const MAX_BRICKS: u8 = 64;
pub const MAX_TNT: u8 = 6;
pub const BOW_CHARGE: u16 = 23;
pub const BUCKET_REFILL: u16 = 165;
pub const SPAWN_DELAY: u16 = 100;
/// Briefly preserve a falling strike when the player clutches into water.
pub const DIVE_TICKS: u16 = 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Arena {
    #[default]
    Sunvault,
    Breakwater,
}

impl Arena {
    pub const ALL: [Self; 2] = [Self::Sunvault, Self::Breakwater];
    pub fn path(self) -> &'static str {
        match self {
            Self::Sunvault => "sunvault",
            Self::Breakwater => "breakwater",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Sunvault => "Sunvault",
            Self::Breakwater => "Breakwater",
        }
    }
    pub fn other(self) -> Self {
        match self {
            Self::Sunvault => Self::Breakwater,
            Self::Breakwater => Self::Sunvault,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Core,
    Flag,
}

impl Mode {
    pub fn path(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Flag => "flag",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Core => "Core Breach",
            Self::Flag => "Capture the Flag",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum Team {
    Tide,
    Flare,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum TeamChoice {
    Tide,
    Flare,
    Random,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Seat {
    pub player: Option<usize>,
    pub required: bool,
}

impl Team {
    pub const ALL: [Team; 2] = [Team::Tide, Team::Flare];
    pub fn of(id: usize) -> Self {
        Self::ALL[id % 2]
    }
    pub fn sign(self) -> i32 {
        if self == Self::Tide { -1 } else { 1 }
    }
    pub fn other(self) -> Self {
        Self::ALL[1 - self as usize]
    }
    pub fn block(self) -> Block {
        if self == Self::Tide { Block::Tide } else { Block::Flare }
    }
    pub fn name(self) -> &'static str {
        if self == Self::Tide { "Tide" } else { "Flare" }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum Item {
    #[default]
    Blade,
    Axe,
    Bow,
    Brick,
    Bucket,
    Tnt,
    Ladder,
    Stair,
    Button,
}

impl Item {
    pub const ALL: [Self; 9] = [
        Self::Blade,
        Self::Axe,
        Self::Bow,
        Self::Brick,
        Self::Bucket,
        Self::Tnt,
        Self::Ladder,
        Self::Stair,
        Self::Button,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Blade => "Blade",
            Self::Axe => "Axe",
            Self::Bow => "Bow",
            Self::Brick => "Brick",
            Self::Bucket => "Water",
            Self::Tnt => "TNT",
            Self::Ladder => "Ladder",
            Self::Stair => "Stair",
            Self::Button => "Button",
        }
    }
}

pub mod key {
    pub const FORWARD: u16 = 1;
    pub const BACK: u16 = 2;
    pub const LEFT: u16 = 4;
    pub const RIGHT: u16 = 8;
    pub const JUMP: u16 = 16;
    pub const SPRINT: u16 = 32;
    pub const SNEAK: u16 = 64;
    pub const ATTACK: u16 = 128;
    pub const USE: u16 = 256;
    pub const ACTIONS: u16 = JUMP | ATTACK | USE;
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub seq: u32,
    pub keys: u16,
    pub yaw: f32,
    pub pitch: f32,
    pub item: Item,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub craft: Option<Recipe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<TeamChoice>,
}

impl Input {
    pub fn held(self, mask: u16) -> bool {
        self.keys & mask != 0
    }
    pub fn valid(self) -> bool {
        self.keys < 512
            && self.pitch.is_finite()
            && self.yaw.is_finite()
            && self.yaw.abs() < 1e5
            && self.pitch.abs() <= 1.571
    }
    pub fn facing(p: &Player) -> Self {
        Self { yaw: p.yaw, pitch: p.pitch, item: p.item, ..Self::default() }
    }
    pub fn look(&mut self, offset: Vec3) {
        self.yaw = offset.z.atan2(offset.x);
        self.pitch = offset.y.atan2(offset.xz_len()).clamp(-1.56, 1.56);
    }
}

pub trait Horizontal {
    fn flat(self) -> Self;
    fn xz_len(self) -> f32;
}
impl Horizontal for Vec3 {
    fn flat(self) -> Self {
        self.with_y(0.)
    }
    fn xz_len(self) -> f32 {
        self.flat().length()
    }
}

pub fn direction(yaw: f32, pitch: f32) -> Vec3 {
    vec3(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Player {
    pub id: usize,
    pub bot: bool,
    #[cfg_attr(test, schemars(with = "[f32; 3]"))]
    pub pos: Vec3,
    #[cfg_attr(test, schemars(with = "[f32; 3]"))]
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub grounded: bool,
    pub sneaking: bool,
    pub guarding: bool,
    pub wet: bool,
    pub hp: i16,
    pub respawn: u16,
    pub immunity: u16,
    pub shield_lock: u16,
    pub dive: u16,
    pub cooldown: u16,
    pub use_delay: u16,
    pub draw: u16,
    pub item: Item,
    pub pack: Pack,
    pub bricks: u8,
    pub tnt: u8,
    pub refill: u16,
    #[cfg_attr(test, schemars(with = "Option<[i32; 3]>"))]
    pub mining: Option<IVec3>,
    pub progress: u16,
    pub kills: u16,
    pub deaths: u16,
    pub captures: u16,
    pub ack: u32,
    pub coyote: u8,
    pub knock: u8,
    #[serde(skip)]
    pub(crate) last_hit: Option<(usize, u32)>,
}
impl Player {
    fn new(id: usize, bot: bool) -> Self {
        let pos = spawn(id);
        let mut aim = Input::default();
        aim.look(-pos.flat() + vec3(0., -3., 0.));
        Self {
            id,
            bot,
            pos,
            vel: Vec3::ZERO,
            yaw: aim.yaw,
            pitch: aim.pitch,
            grounded: true,
            sneaking: false,
            guarding: false,
            wet: false,
            hp: HP,
            respawn: 0,
            immunity: 60,
            shield_lock: 0,
            dive: 0,
            cooldown: 0,
            use_delay: 0,
            draw: 0,
            item: Item::Blade,
            pack: Pack::default(),
            bricks: MAX_BRICKS,
            tnt: MAX_TNT,
            refill: 0,
            mining: None,
            progress: 0,
            kills: 0,
            deaths: 0,
            captures: 0,
            ack: 0,
            coyote: 0,
            knock: 0,
            last_hit: None,
        }
    }
    pub fn team(&self) -> Team {
        Team::of(self.id)
    }
    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::Y * if self.sneaking { 1.36 } else { 1.59 }
    }
    pub fn dir(&self) -> Vec3 {
        direction(self.yaw, self.pitch)
    }
    pub fn alive(&self) -> bool {
        self.hp > 0
    }
    pub fn name(&self) -> &'static str {
        if self.bot {
            ["Ibis", "Sable", "Mako", "Dune", "Kite", "Finch", "Rio", "Pip"][self.id]
        } else {
            ["Pilot 1", "Pilot 2", "Pilot 3", "Pilot 4", "Pilot 5", "Pilot 6", "Pilot 7", "Pilot 8"][self.id]
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum Flag {
    #[default]
    Home,
    Held(usize),
    Dropped(#[cfg_attr(test, schemars(with = "[f32; 3]"))] Vec3, u16),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum ShotKind {
    Arrow,
    Embedded,
    Charge,
    Tnt,
    Shell,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Shot {
    pub id: u32,
    pub owner: usize,
    pub kind: ShotKind,
    #[cfg_attr(test, schemars(with = "[f32; 3]"))]
    pub pos: Vec3,
    #[cfg_attr(test, schemars(with = "[f32; 3]"))]
    pub vel: Vec3,
    pub fuse: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Cannon {
    #[cfg_attr(test, schemars(with = "[i32; 3]"))]
    pub cell: IVec3,
    pub yaw: f32,
    pub pitch: f32,
    pub reload: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum Effect {
    Swing,
    Arrow,
    Impact,
    Parry,
    Shatter,
    Damage,
    Frag,
    Fall,
    Respawn,
    Place,
    Mine,
    Iron,
    Craft(Recipe),
    Pour,
    Save,
    /// A critical strike after a water landing. Carries the health actually lost.
    DiveHit(u8),
    Spring,
    Fuse,
    Launch,
    Blast,
    Foam,
    Breach,
    Seal,
    Steal,
    Return,
    Capture,
    Win,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Event {
    pub kind: Effect,
    #[cfg_attr(test, schemars(with = "[f32; 3]"))]
    pub pos: Vec3,
    pub actor: usize,
    pub target: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct State {
    pub arena: Arena,
    pub mode: Mode,
    pub round: u32,
    pub tick: u32,
    /// Shared pre-match time in ticks. The match clock stays at zero until it expires.
    pub countdown: u32,
    pub seats: [Option<Seat>; SLOTS],
    pub players: Vec<Player>,
    pub shots: Vec<Shot>,
    pub cannons: Vec<Cannon>,
    /// Remaining charge in Core, captured flags in Flag.
    pub scores: [u16; 2],
    pub holes: [u8; 2],
    pub flags: [Flag; 2],
    pub winner: Option<Team>,
    pub ended: Option<u32>,
    pub practice: bool,
}

impl State {
    pub fn flag_pos(&self, team: Team) -> Vec3 {
        match self.flags[team as usize] {
            Flag::Home => world::home(team),
            Flag::Held(id) => self.players[id].pos,
            Flag::Dropped(p, _) => p,
        }
    }
    pub fn carrying(&self, id: usize) -> bool {
        self.flags.contains(&Flag::Held(id))
    }
    pub fn nearby_cannon(&self, id: usize, terrain: &world::Terrain) -> Option<usize> {
        let player = &self.players[id];
        self.cannons.iter().position(|c| {
            let mount = world::center(c.cell) + Vec3::Y * 0.59;
            player.eye().distance(mount) <= 3.9 && terrain.visible(player.eye(), mount)
        })
    }
}

/// A full player/projectile snapshot plus only the voxels and effects since the previous frame.
/// The first frame on a socket contains its assigned seat and the complete map patch.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Frame {
    pub seat: Option<usize>,
    pub state: State,
    pub edits: Vec<Edit>,
    pub events: Vec<Event>,
}
