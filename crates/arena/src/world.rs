//! Finite voxel field shared by the renderer and the authoritative simulation.
//! Positions refer to the low corner of a voxel. Feet on the deck are at y = 9.
use std::collections::{BTreeMap, BTreeSet};

use glam::{IVec3, Vec3, ivec3, vec3};
use serde::{Deserialize, Serialize};

use crate::{Arena, Team};

pub const HALF_X: i32 = 48;
pub const HALF_Z: i32 = 24;
pub const HEIGHT: i32 = 36;
pub const DECK: i32 = 8;
pub const CHUNK: i32 = 8;
pub const CHUNKS_X: i32 = HALF_X * 2 / CHUNK;
pub const CHUNKS_Z: i32 = HALF_Z * 2 / CHUNK;
pub const REACH: f32 = 5.7;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum Block {
    #[default]
    Air,
    Basalt,
    Stone,
    Turf,
    Soil,
    Tile,
    Beam,
    Copper,
    Plank,
    Tide,
    Flare,
    Anchor,
    Spring,
    Water,
    Cannon,
    Bark,
    Leaf,
    Bloom,
    Lamp,
    Iron,
    Bedrock,
    Button,
    Ladder(Facing),
    Stair(Facing),
    Glass,
    Marble,
    Slate,
    Patina,
    Cedar,
    Fluted,
    Brick,
}

/// Direction up the steps, or toward the wall supporting a ladder.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum Facing {
    East,
    West,
    North,
    South,
}

impl Facing {
    pub const ALL: [Self; 4] = [Self::East, Self::West, Self::North, Self::South];

    pub fn from_dir(d: Vec3) -> Self {
        if d.x.abs() > d.z.abs() {
            if d.x > 0. { Self::East } else { Self::West }
        } else if d.z > 0. {
            Self::South
        } else {
            Self::North
        }
    }

    pub fn dir(self) -> IVec3 {
        match self {
            Self::East => IVec3::X,
            Self::West => IVec3::NEG_X,
            Self::North => IVec3::NEG_Z,
            Self::South => IVec3::Z,
        }
    }

    /// The two collision boxes also drive rendering and precise picking.
    pub fn steps(self) -> [(Vec3, Vec3); 2] {
        let d = self.dir().as_vec3();
        [
            (Vec3::ZERO, vec3(1., 0.5, 1.)),
            (Vec3::Y * 0.5 + d.max(Vec3::ZERO) * 0.5, Vec3::ONE + d.min(Vec3::ZERO) * 0.5),
        ]
    }

    pub fn rails(self) -> (Vec3, Vec3) {
        let d = self.dir().as_vec3();
        (d.max(Vec3::ZERO) * 0.83, Vec3::ONE + d.min(Vec3::ZERO) * 0.83)
    }
}

impl Block {
    pub fn solid(self) -> bool {
        !matches!(self, Self::Air | Self::Water | Self::Ladder(_) | Self::Button)
    }

    pub fn full(self) -> bool {
        self.solid() && !matches!(self, Self::Stair(_))
    }

    pub fn replaceable(self) -> bool {
        matches!(self, Self::Air | Self::Water)
    }

    pub fn team(self) -> Option<Team> {
        match self {
            Self::Tide => Some(Team::Tide),
            Self::Flare => Some(Team::Flare),
            _ => None,
        }
    }

    pub fn breakable(self) -> bool {
        !self.replaceable()
            && !matches!(self, Self::Basalt | Self::Bedrock | Self::Anchor | Self::Spring | Self::Cannon)
    }

    pub fn mining_ticks(self) -> u16 {
        match self {
            Self::Iron => 54,
            Self::Button => 12,
            Self::Ladder(_) => 6,
            Self::Marble
            | Self::Fluted
            | Self::Slate
            | Self::Patina
            | Self::Brick
            | Self::Stone
            | Self::Tile
            | Self::Copper
            | Self::Beam => 19,
            Self::Turf | Self::Soil | Self::Leaf | Self::Bloom => 6,
            _ => 10,
        }
    }
}

/// Both spawn exits have a stockpile. Two smaller deposits are contested at mid.
pub fn iron_nodes(team: Team) -> [IVec3; 14] {
    let sign = team.sign();
    std::array::from_fn(|i| {
        let z = if i % 2 == 0 { sign } else { -sign };
        let (x, y, depth) =
            [(35, 9, 5), (35, 9, 6), (35, 10, 6), (35, 10, 7), (34, 9, 5), (35, 9, 7), (4, 9, 8)][i / 2];
        ivec3(x * sign, y, depth * z)
    })
}

pub fn defense_floor(p: IVec3) -> bool {
    p.y == DECK && (p.x.abs() - 31).abs() <= 4 && p.z.abs() <= 4
}

pub fn objective(team: Team) -> IVec3 {
    ivec3(team.sign() * 31, DECK + 2, 0)
}

pub fn home(team: Team) -> Vec3 {
    objective(team).as_vec3() + vec3(0.5, -1.0, 0.5)
}

pub fn spawn(id: usize) -> Vec3 {
    let team = Team::of(id);
    let z = [-4., 4., -2., 2.][id / 2 % 4] * -team.sign() as f32;
    vec3(team.sign() as f32 * 38. + 0.5, DECK as f32 + 1., z + 0.5)
}

pub fn center(p: IVec3) -> Vec3 {
    p.as_vec3() + Vec3::splat(0.5)
}

pub fn cell(point: Vec3) -> IVec3 {
    point.floor().as_ivec3()
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum Flow {
    Source,
    // Horizontal steps since the source or last drop. Zero is a falling column.
    Stream(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Edit(#[cfg_attr(test, schemars(with = "[i32; 3]"))] pub IVec3, pub Block, pub Option<Flow>);

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub voxel: IVec3,
    pub face: IVec3,
    pub distance: f32,
}

impl Hit {
    pub fn outside(self) -> IVec3 {
        self.voxel + self.face
    }
}

#[derive(Clone)]
pub struct Terrain {
    pub arena: Arena,
    blocks: Vec<Block>,
    // Full patch for late joiners. Only changes since the last broadcast go on ordinary frames.
    patch: BTreeMap<u32, (Block, Edit)>,
    pending: Vec<Edit>,
    dirty: BTreeSet<(i32, i32)>,
}

impl Default for Terrain {
    fn default() -> Self {
        Self::new()
    }
}

impl Terrain {
    pub fn new() -> Self {
        Self::on_map(Arena::default())
    }

    pub fn on_map(arena: Arena) -> Self {
        let b = arena.bounds();
        let mut world = Self {
            arena,
            blocks: vec![Block::Air; (b.x * 2 * b.z * 2 * b.y) as usize],
            patch: BTreeMap::new(),
            pending: Vec::new(),
            dirty: BTreeSet::new(),
        };
        super::map::generate(&mut world, arena);
        world.invalidate_all();
        world
    }

    pub fn invalidate_all(&mut self) {
        for x in 0..self.arena.bounds().x * 2 / CHUNK {
            for z in 0..self.arena.bounds().z * 2 / CHUNK {
                self.dirty.insert((x, z));
            }
        }
    }

    pub fn take_dirty(&mut self) -> BTreeSet<(i32, i32)> {
        std::mem::take(&mut self.dirty)
    }

    pub fn contains(p: IVec3) -> bool {
        (-HALF_X..HALF_X).contains(&p.x) && (-HALF_Z..HALF_Z).contains(&p.z) && (0..HEIGHT).contains(&p.y)
    }

    pub fn buildable(p: IVec3) -> bool {
        Self::contains(p)
            && p.y > 0
            && p.y < HEIGHT - 2
            && !(p.x.abs() >= 36 && p.x.abs() <= 41 && p.z.abs() <= 6 && (9..13).contains(&p.y))
    }

    pub fn contains_cell(&self, p: IVec3) -> bool {
        self.arena.contains(p)
    }
    pub fn can_build(&self, p: IVec3) -> bool {
        if self.arena.imported() {
            let a = cell(self.arena.spawn(0));
            let b = cell(self.arena.spawn(self.arena.slots() - 2));
            return self.contains_cell(p)
                && p.y > 0
                && p.y < self.arena.bounds().y - 2
                && !((a.x.abs()..=b.x.abs()).contains(&p.x.abs())
                    && p.z.abs() <= a.z.abs()
                    && (a.y..a.y + 4).contains(&p.y));
        }
        let (start, end, half) = self.arena.spawn_pad();
        self.contains_cell(p)
            && p.y > if self.arena == Arena::Breakwater { crate::SEA_LEVEL.floor() as i32 } else { 0 }
            && p.y < self.arena.bounds().y - 2
            && !((start..=end).contains(&p.x.abs()) && p.z.abs() <= half && (9..13).contains(&p.y))
    }
    fn index(&self, p: IVec3) -> usize {
        let b = self.arena.bounds();
        ((p.y * b.z * 2 + p.z + b.z) * b.x * 2 + p.x + b.x) as usize
    }
    pub fn get(&self, p: IVec3) -> Block {
        if self.contains_cell(p) { self.blocks[self.index(p)] } else { Block::Air }
    }

    pub(crate) fn populate(&mut self, p: IVec3, b: Block) {
        assert!(self.contains_cell(p), "{p:?}");
        let i = self.index(p);
        self.blocks[i] = b;
    }

    pub fn set(&mut self, p: IVec3, b: Block) -> bool {
        self.apply(Edit(p, b, None))
    }

    pub fn flow(&self, p: IVec3) -> Option<Flow> {
        if self.get(p) != Block::Water {
            return None;
        }
        let (_, edit) = self.patch.get(&(self.index(p) as u32))?;
        edit.2
    }

    pub fn apply(&mut self, edit: Edit) -> bool {
        let Edit(p, b, flow) = edit;
        if !self.contains_cell(p) || (self.get(p) == b && self.flow(p) == flow) {
            return false;
        }
        let i = self.index(p);
        let original = self.patch.get(&(i as u32)).map_or(self.blocks[i], |(base, _)| *base);
        self.blocks[i] = b;
        if original == b && flow.is_none() {
            self.patch.remove(&(i as u32));
        } else {
            self.patch.insert(i as u32, (original, edit));
        }
        self.pending.push(edit);
        // Updating neighbours also handles the edges of chunks and vertex occlusion.
        for x in p.x - 1..=p.x + 1 {
            for z in p.z - 1..=p.z + 1 {
                if self.contains_cell(ivec3(x, p.y, z)) {
                    self.dirty
                        .insert(((x + self.arena.bounds().x) / CHUNK, (z + self.arena.bounds().z) / CHUNK));
                }
            }
        }
        true
    }

    pub fn patch(&self) -> Vec<Edit> {
        self.patch.values().map(|(_, edit)| *edit).collect()
    }

    pub fn take_edits(&mut self) -> Vec<Edit> {
        std::mem::take(&mut self.pending)
    }

    /// Grid traversal. Stops at the first face, including when aiming exactly along an axis.
    pub fn trace(&self, from: Vec3, dir: Vec3, range: f32, water: bool) -> Option<Hit> {
        self.trace_inner(from, dir, range, water, false)
    }

    pub fn pick(&self, from: Vec3, dir: Vec3, range: f32, water: bool) -> Option<Hit> {
        self.trace_inner(from, dir, range, water, true)
    }

    fn trace_inner(&self, from: Vec3, dir: Vec3, range: f32, water: bool, tools: bool) -> Option<Hit> {
        if !dir.is_finite() || dir.length_squared() < 0.001 {
            return None;
        }
        let mut p = cell(from);
        let step = dir.signum().as_ivec3();
        let delta = dir.abs().max(Vec3::splat(1e-8)).recip();
        let edges = p.as_vec3() + step.max(IVec3::ZERO).as_vec3();
        let mut next = (edges - from).abs() * delta;
        for axis in 0..3 {
            if dir[axis].abs() < 1e-8 {
                next[axis] = f32::INFINITY;
            }
        }
        let mut face = IVec3::ZERO;
        let mut distance = 0.;
        while distance <= range {
            let b = self.get(p);
            let cast = |bounds| hit_shape(from, dir, range, p, bounds);
            let hit = match b {
                Block::Stair(d) => {
                    d.steps().into_iter().filter_map(cast).min_by(|a, b| a.distance.total_cmp(&b.distance))
                }
                Block::Ladder(d) if tools => cast(d.rails()),
                Block::Button if tools => cast((vec3(0.16, 0., 0.16), vec3(0.84, 0.17, 0.84))),
                _ if b.solid() || (water && b == Block::Water) => Some(Hit { voxel: p, face, distance }),
                _ => None,
            };
            if hit.is_some() {
                return hit;
            }
            // Keep each axis scalar in the hot traversal loop. Preserve X, Y, Z tie order.
            if next.x <= next.y && next.x <= next.z {
                distance = next.x;
                next.x += delta.x;
                p.x += step.x;
                face = ivec3(-step.x, 0, 0);
            } else if next.y <= next.z {
                distance = next.y;
                next.y += delta.y;
                p.y += step.y;
                face = ivec3(0, -step.y, 0);
            } else {
                distance = next.z;
                next.z += delta.z;
                p.z += step.z;
                face = ivec3(0, 0, -step.z);
            }
        }
        None
    }

    pub fn visible(&self, from: Vec3, to: Vec3) -> bool {
        let diff = to - from;
        self.trace(from, diff.normalize_or_zero(), diff.length() - 0.05, false).is_none()
    }
}

/// Intersect the actual parts of a partial block. Air above a tread remains a clear shot.
fn hit_shape(origin: Vec3, dir: Vec3, range: f32, voxel: IVec3, (min, max): (Vec3, Vec3)) -> Option<Hit> {
    let from = origin - voxel.as_vec3();
    let mut near: f32 = 0.;
    let mut far = range;
    let mut face = IVec3::ZERO;
    for axis in 0..3 {
        if dir[axis].abs() < 1e-8 {
            if from[axis] < min[axis] || from[axis] > max[axis] {
                return None;
            }
        } else {
            let a = (min[axis] - from[axis]) / dir[axis];
            let b = (max[axis] - from[axis]) / dir[axis];
            if a.min(b) > near {
                near = a.min(b);
                face = IVec3::ZERO;
                face[axis] = -dir[axis].signum() as i32;
            }
            far = far.min(a.max(b));
            if near > far {
                return None;
            }
        }
    }
    Some(Hit { voxel, face, distance: near })
}
