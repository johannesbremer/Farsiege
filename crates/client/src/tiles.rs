//! One exposed-face mesh per dirty chunk and material. A small generated tile atlas
//! gives each surface a readable silhouette and pattern without per-voxel entities.
pub mod water;

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    mesh::Indices,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use rift_arena::{
    Team,
    world::{
        Block::{self, *},
        CHUNK, Terrain, center,
    },
};

pub fn color(rgb: u32) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub fn tint(rgb: u32, k: f32) -> [f32; 4] {
    let c = color(rgb).to_linear();
    [c.red * k, c.green * k, c.blue * k, 1.]
}

pub fn team_rgb(team: Team) -> u32 {
    if team == Team::Tide { 0x16c9ee } else { 0xff6945 }
}

pub fn pixels(width: u32, height: u32, data: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d { width, height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    image
}

const TILE: u32 = 16;
const TILES: u32 = 22;
const TURF_SIDE: u32 = 21;
const BLOCKS: [Block; 21] = [
    Air, Basalt, Stone, Turf, Soil, Tile, Beam, Copper, Plank, Tide, Flare, Anchor, Spring, Water, Cannon,
    Bark, Leaf, Bloom, Lamp, Iron, Bedrock,
];

pub fn atlas(p: &crate::theme::Theme) -> Image {
    let mut data = Vec::new();
    for y in 0..TILE as i32 {
        for tile in 0..TILES {
            for x in 0..TILE as i32 {
                data.extend_from_slice(&texel(p, tile, x, y));
            }
        }
    }
    pixels(TILES * TILE, TILE, data)
}

fn texel(p: &crate::theme::Theme, tile: u32, x: i32, y: i32) -> [u8; 4] {
    let h = |x: i32, y: i32| (x * 137 + y * 677 + x * y * 77 + x * x * 39 + y * y * 13).rem_euclid(113);
    let noise = h(x, y);
    let patch = h(x / 3, y / 2);
    let edge = x.min(15 - x).min(y).min(15 - y);
    let offset = (noise % 7) - 3 + (patch % 9) - 4;
    let r = (x * 2 - 15).abs() + (y * 2 - 15).abs();
    let mut b = BLOCKS.get(tile as usize).copied().unwrap_or(Air);
    if tile == TURF_SIDE {
        b = if y <= 3 + h(x / 3, 0) % 3 { Turf } else { Soil };
    }
    let mut shade = offset;
    let base: u32 = match b {
        Air => 0xffffff,
        Basalt => {
            if y == 0 || y == 8 || (x + (y / 8) * 8) % 16 == 0 {
                shade -= 13;
            }
            p.basalt
        }
        Iron => {
            // Riveted alloy blocks have a bright ingot stamp on all six sides.
            if edge == 0 {
                0x586e89
            } else if edge == 1 {
                if x == 14 || y == 14 { 0x90a7bf } else { 0xf3ffff }
            } else if matches!(x, 3 | 12) && matches!(y, 3 | 12) {
                0x58708b
            } else if (5..=10).contains(&y) && (4..=11).contains(&(x + (y - 7) / 2)) {
                if y == 5 || x + (y - 7) / 2 == 4 {
                    0xf9ffff
                } else if y >= 9 {
                    0x536d8e
                } else {
                    0x7d99b7
                }
            } else if (x + y) % 13 <= 2 {
                0xe7f5ff
            } else {
                0xc6deec
            }
        }
        Bedrock => {
            let slab = h(x / 4, y / 3);
            if edge == 0 {
                0x161b30
            } else if (2..=4).contains(&x.min(15 - x)) && y.min(15 - y) == 2
                || (2..=4).contains(&y.min(15 - y)) && x.min(15 - x) == 2
            {
                0xa59c88
            } else if slab < 37 {
                0x515670
            } else if slab > 79 {
                0x282e48
            } else {
                0x3c4259
            }
        }
        Stair(_) | Ladder(_) | Block::Button => unreachable!("partial blocks use custom geometry"),
        Tile | Stone => {
            if x == 15 || y == 15 {
                shade -= 26;
            } else if x == 0 || y == 0 {
                shade += 13;
            }
            if noise == 17 || (x == 4 && y == 11) {
                shade -= 16;
            }
            if b == Tile { p.tile } else { p.stone }
        }
        Turf => {
            if noise < 10 && tile != TURF_SIDE {
                shade += 18;
            }
            p.turf
        }
        Soil => p.soil,
        Beam | Bark => {
            if x % 4 == 0 {
                shade -= 15;
            }
            if h(x, y / 8) % 4 == 0 {
                shade += 14;
            }
            if b == Beam { p.beam } else { p.bark }
        }
        Plank => {
            if y % 5 == 0 {
                shade -= 25;
            }
            if x == 0 || x == 15 {
                shade -= 9;
            }
            if h(x / 7, y) < 24 {
                shade += 12;
            }
            p.plank
        }
        Copper => {
            if edge == 0 {
                shade -= 32;
            }
            if edge == 1 {
                shade += 21;
            }
            if (x == 3 || x == 12) && (y == 3 || y == 12) {
                return [255, 227, 144, 255];
            }
            p.copper
        }
        Tide | Flare => {
            if edge == 0 {
                shade -= 23;
            }
            if edge == 1 && y < 12 {
                shade += 11;
            }
            if (x + y) % 8 == 0 {
                shade += 4;
            }
            if b == Tide { 0x149dc5 } else { 0xe55035 }
        }
        Anchor => {
            if r < 12 || edge == 1 {
                0xffdf7c
            } else {
                0x55415d
            }
        }
        Spring => {
            let arrow = 7 - (x * 2 - 15).abs() / 2;
            if edge == 0 {
                0x725788
            } else if (arrow + y) % 6 <= 2 && edge > 2 {
                0xf3fdff
            } else {
                0xa35df7
            }
        }
        Water => {
            if y == 0 || (h(x / 5, y) > 102 && y % 3 == 0) {
                shade += 45;
            }
            0x2fc4ea
        }
        Cannon => {
            if edge <= 1 || y == 5 {
                0xe7953c
            } else {
                0x344263
            }
        }
        Leaf | Bloom => {
            if h(x / 2, y / 2) < 25 {
                shade += 21;
            }
            if patch < 16 {
                shade -= 27;
            }
            if b == Leaf { p.leaf } else { p.bloom }
        }
        Lamp => p.lamp,
    };
    let channel = |shift: u32| (((base >> shift) & 255) as i32 + shade).clamp(0, 255) as u8;
    [channel(16), channel(8), channel(0), 255]
}

#[derive(Default)]
pub struct Batch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Option<Vec<[f32; 2]>>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

// Each basis is right handed, u cross v = outward normal.
const FACES: [(IVec3, IVec3, IVec3); 6] = [
    (IVec3::X, IVec3::NEG_Z, IVec3::Y),
    (IVec3::NEG_X, IVec3::Z, IVec3::Y),
    (IVec3::Y, IVec3::X, IVec3::NEG_Z),
    (IVec3::NEG_Y, IVec3::X, IVec3::Z),
    (IVec3::Z, IVec3::X, IVec3::Y),
    (IVec3::NEG_Z, IVec3::NEG_X, IVec3::Y),
];

const CORNERS: [(i32, i32); 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];

// Bits 0, 1, 2 select the positive X, Y, Z side respectively, in FACES winding order.
const FACE_CORNERS: [[usize; 4]; 6] =
    [[5, 1, 3, 7], [0, 4, 6, 2], [6, 7, 3, 2], [0, 1, 5, 4], [4, 5, 7, 6], [1, 0, 2, 3]];

impl Batch {
    pub fn textured() -> Self {
        Self { uvs: Some(Vec::new()), ..default() }
    }

    pub fn empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub fn quad(&mut self, pos: [Vec3; 4], normal: Vec3, colors: [[f32; 4]; 4], tile: u32) {
        let start = self.positions.len() as u32;
        self.positions.extend(pos.map(|v| v.to_array()));
        self.normals.extend([normal.to_array(); 4]);
        self.colors.extend(colors);
        if let Some(uvs) = &mut self.uvs {
            let x0 = (tile as f32 + 0.006) / TILES as f32;
            let x1 = (tile as f32 + 0.994) / TILES as f32;
            uvs.extend([[x0, 0.994], [x1, 0.994], [x1, 0.006], [x0, 0.006]]);
        }
        let order = if colors[0][0] + colors[2][0] > colors[1][0] + colors[3][0] {
            [0, 1, 3, 1, 2, 3]
        } else {
            [0, 1, 2, 0, 2, 3]
        };
        self.indices.extend(order.map(|i| i + start));
    }

    pub fn cube(&mut self, pos: Vec3, size: Vec3, rgb: u32) {
        self.rotated(pos, size, Quat::IDENTITY, rgb);
    }
    pub fn rotated(&mut self, pos: Vec3, size: Vec3, rot: Quat, rgb: u32) {
        // Three faces share each corner. Keep separate normals and shading at the seams.
        let half = size * 0.5;
        let corners: [Vec3; 8] = std::array::from_fn(|i| {
            let sign = |bit: usize| if i & bit == 0 { -1. } else { 1. };
            pos + rot * (half * vec3(sign(1), sign(2), sign(4)))
        });
        let base = color(rgb).to_linear();
        for ((n, _, _), indices) in FACES.into_iter().zip(FACE_CORNERS) {
            let normal = rot * n.as_vec3();
            let light = 0.84 + 0.14 * normal.y + 0.08 * normal.z;
            let shade = [base.red * light, base.green * light, base.blue * light, 1.];
            self.quad(indices.map(|i| corners[i]), normal, [shade; 4], 0);
        }
    }

    pub fn finish(self) -> Mesh {
        // Batches are always replaced wholesale. Let Bevy move their buffers into the renderer.
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices));
        if let Some(uvs) = self.uvs {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        }
        mesh
    }
}

/// Small build pieces share a batch with the rock faces in their chunk.
fn detail(batch: &mut Batch, pos: Vec3, block: Block) -> bool {
    let c = pos + Vec3::splat(0.5);
    match block {
        Stair(d) => {
            let forward = d.dir().as_vec3();
            let side = forward.cross(Vec3::Y).abs();
            for (i, (min, max)) in d.steps().into_iter().enumerate() {
                let top = pos + (min + max) * 0.5 + Vec3::Y * 0.25;
                let width = side + forward.abs() * 0.5;
                batch.cube(pos + (min + max) * 0.5, max - min, 0x9b593f);
                let nose = top - forward * (0.25 - 0.004 + if i == 0 { 0.25 } else { 0. });
                batch.cube(nose + forward * 0.242 - Vec3::Y * 0.043, width + Vec3::Y * 0.089, 0xe8a361);
                batch.cube(
                    nose + forward * 0.231 + Vec3::Y * 0.002,
                    side + forward.abs() * 0.025 + Vec3::Y * 0.004,
                    0x9b593f,
                );
                for sign in [-1., 1.] {
                    let brace = nose + side * (0.371 * sign) - Vec3::Y * 0.24;
                    batch.cube(brace, side * 0.101 + forward.abs() * 0.027 + Vec3::Y * 0.48, 0x633e3b);
                    batch.cube(brace - forward * 0.015, Vec3::splat(0.062), 0xffc15d);
                }
            }
        }
        Ladder(d) => {
            let forward = d.dir().as_vec3();
            let side = forward.cross(Vec3::Y);
            let base = c + forward * 0.418;
            for dy in [-0.332, 0., 0.332] {
                let rung = base + Vec3::Y * dy;
                batch.cube(rung, side.abs() * 0.72 + forward.abs() * 0.09 + Vec3::Y * 0.102, 0xf1ad5f);
                batch.cube(
                    rung + Vec3::Y * 0.04,
                    side.abs() * 0.63 + forward.abs() * 0.099 + Vec3::Y * 0.024,
                    0xffde8a,
                );
            }
            for sign in [-1., 1.] {
                let rail = base + side * (0.36 * sign);
                batch.cube(rail, vec3(0.112, 1., 0.112), 0x874737);
                for y in [-0.326, 0.326] {
                    batch.cube(rail + Vec3::Y * y, vec3(0.142, 0.109, 0.142), 0xd98941);
                    batch.cube(rail + Vec3::Y * y - forward * 0.063, Vec3::splat(0.058), 0xffdc79);
                }
            }
        }
        Block::Button => {
            let plate = c - Vec3::Y * 0.456;
            batch.cube(plate, vec3(0.64, 0.085, 0.5), 0x161d31);
            batch.cube(plate + Vec3::Y * 0.046, vec3(0.57, 0.046, 0.435), 0x9f6135);
            batch.cube(plate + Vec3::Y * 0.091, vec3(0.42, 0.065, 0.33), 0xffc951);
            batch.cube(plate + Vec3::Y * 0.13, vec3(0.24, 0.015, 0.068), 0xfff7be);
        }
        _ => return false,
    }
    true
}

pub fn chunk(w: &Terrain, x: i32, z: i32) -> ([Batch; 2], Vec<water::Surface>) {
    let mut surfaces = Vec::new();
    let mut batches = [Batch::textured(), Batch::textured()];
    let bounds = w.arena.bounds();
    let start = IVec3::new(x * CHUNK - bounds.x, 0, z * CHUNK - bounds.z);
    for y in 0..bounds.y {
        for xi in 0..CHUNK {
            for zi in 0..CHUNK {
                let p = start + IVec3::new(xi, y, zi);
                let b = w.get(p);
                if b == Air {
                    continue;
                }
                let liquid = b == Water;
                // Continue the falls below the playable world, fading into the mist.
                let waterfall = liquid && y == 0 && w.arena == rift_arena::Arena::Fjord;
                let batch = &mut batches[liquid as usize];
                if detail(batch, p.as_vec3(), b) {
                    continue;
                }
                let tile_of = |block| BLOCKS.iter().position(|&id| id == block).expect("missing tile") as u32;
                let base_tile = tile_of(b);
                let surface = liquid && w.get(p + IVec3::Y) != Water;
                if surface
                    && let Some(flow) = w.flow(p)
                    && !w.get(p + IVec3::Y).full()
                {
                    surfaces.push(water::Surface::new(w, p, flow));
                    continue;
                }
                let var = 0.953 + ((p.x * 61 + p.z * 127 + y * 163).rem_euclid(11) as f32) * 0.009;
                for (n, u, v) in FACES {
                    let neighbor = w.get(p + n);
                    if neighbor.full() || (liquid && neighbor == Water) || (waterfall && n.y < 0) {
                        continue;
                    }
                    let tile = match b {
                        Turf if n.y == 0 => TURF_SIDE,
                        Turf if n.y == -1 => tile_of(Soil),
                        _ => base_tile,
                    };
                    let pos = CORNERS.map(|(i, j)| {
                        let corner = (n + u * i + v * j).as_vec3() * 0.5;
                        let mut point = center(p) + corner;
                        if surface && corner.y > 0. {
                            point.y -= 0.095;
                        }
                        point
                    });
                    let colors = CORNERS.map(|(i, j)| {
                        let a = w.get(p + n + u * i).solid();
                        let b = w.get(p + n + v * j).solid();
                        let c = w.get(p + n + u * i + v * j).solid();
                        let count = if a && b { 3 } else { a as usize + b as usize + c as usize };
                        let brightness = var * [1., 0.82, 0.68, 0.53][count];
                        [brightness, brightness, brightness, 1.]
                    });
                    batch.quad(pos, n.as_vec3(), colors, tile);
                    if waterfall && n.y == 0 {
                        let drop = |mut point: Vec3| {
                            // Shared endpoints keep the falling sheet continuous.
                            point.y = -22. + (point.z * 2.3).sin() * 4.;
                            point
                        };
                        let tail = [drop(pos[0]), drop(pos[1]), pos[1], pos[0]];
                        let clear = [1., 1., 1., 0.];
                        batch.quad(tail, n.as_vec3(), [clear, clear, colors[1], colors[0]], tile);
                    }
                }
            }
        }
    }
    (batches, surfaces)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_corners_preserve_every_face_and_shade() {
        let pos = vec3(7.5, -0.75, 4.);
        let size = vec3(0.3, 1.7, 0.62);
        let rgb = 0xff6945;
        for rot in [Quat::IDENTITY, Quat::from_euler(EulerRot::XYZ, 1.2, -0.7, 0.3)] {
            let mut plain = Batch::default();
            let mut textured = Batch::textured();
            plain.rotated(pos, size, rot, rgb);
            textured.rotated(pos, size, rot, rgb);
            let mut expected = Batch::textured();
            for (n, u, v) in FACES {
                let normal = rot * n.as_vec3();
                let points = CORNERS.map(|(i, j)| pos + rot * (size * (n + u * i + v * j).as_vec3() * 0.5));
                let light = 0.84 + 0.14 * normal.y + 0.08 * normal.z;
                expected.quad(points, normal, [tint(rgb, light); 4], 0);
            }
            assert_eq!(textured.uvs, expected.uvs);
            assert!(plain.uvs.is_none());
            for batch in [plain, textured] {
                assert_eq!(batch.positions, expected.positions);
                assert_eq!(batch.normals, expected.normals);
                assert_eq!(batch.colors, expected.colors);
                assert_eq!(batch.indices, expected.indices);
            }
        }
    }

    #[test]
    fn interior_voxels_are_culled_and_normals_face_out() {
        let w = Terrain::new();
        let ([b, _], _) = chunk(&w, 6, 3);
        assert!(b.indices.len() < 64 * 9 * 36);
        assert!(b.indices.len() > 64 * 6);
        for triangle in b.indices.as_chunks::<3>().0 {
            let vertices = |i: usize| Vec3::from_array(b.positions[triangle[i] as usize]);
            let normal = Vec3::from_array(b.normals[triangle[0] as usize]);
            assert!((vertices(1) - vertices(0)).cross(vertices(2) - vertices(0)).dot(normal) > 0.);
        }
    }
}
