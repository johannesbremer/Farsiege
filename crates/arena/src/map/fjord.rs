//! Fjord. Two glacial channels separate the main field from elevated coast paths.
use crate::{
    Team,
    world::{Block, Terrain},
};
use glam::ivec3;

pub(super) fn build(w: &mut Terrain, team: Team) {
    use Block::{Basalt, Beam, Lamp, Plank, Stone, Tile, Turf, Water};
    let side = team.sign();
    let mut put = |x, y, z, block| w.populate(ivec3(side * (26 + x), y, side * z), block);

    for x in 0_i32..=78 {
        for z in -34_i32..=34 {
            let coast = z.abs();
            // The outer shores taper toward the ends. Keep the two front
            // promontories long enough to launch bridges from either flank.
            let rough = ((x * 37 + z * 13 + x * z * 3).rem_euclid(17) - 8) / 3;
            let edge = (34 - coast).min(78 - x).min(x + 1);
            if coast > 12 && (edge < rough || coast > 24 + x.min(10) - rough) {
                continue;
            }

            // Overlapping anisotropic spires, with a folded rock face and a
            // lower hanging valley between the two highest summits.
            let mut height = 8;
            for (px, pz, summit) in [(58, -22, 49), (67, -10, 64), (60, 12, 57), (54, 25, 39)] {
                let dx = (x - px).abs();
                let dz = (z - pz).abs();
                let fold = (dx * 2 + dz).rem_euclid(9).min(4);
                let fall = (2 * dx + dz).max(2 * dz + dx) + fold;
                height = height.max(summit - fall + rough);
            }
            height = height.min(64);
            let channel = (14..=18).contains(&coast) && x < 42;
            if channel {
                height = 4;
            } else if coast >= 20 {
                // Three walkable ramps on each bank leading up to the shelf.
                let ramp = (x - 6).abs().min((x - 21).abs()).min((x - 36).abs());
                height = height.max(8 + (coast - 20).min(ramp).min(4));
            }
            let bottom = (5 - edge / 2 + rough).clamp(1, height);
            for y in bottom..=height {
                let block = if y >= 32 + rough * 2 && y >= height - 2 {
                    Tile
                } else if y == height && (8..=13).contains(&height) {
                    Turf
                } else if y < 5 || (y + x / 4 + z / 5).rem_euclid(11) < 2 {
                    Basalt
                } else {
                    Stone
                };
                put(x, y, z, block);
            }
            if channel {
                for y in 5..=7 {
                    put(x, y, z, Water);
                }
            }
        }
    }

    for bank in [-1, 1] {
        for span in [6, 21, 36] {
            for x in span - 1..=span + 1 {
                for z in 13..=19 {
                    put(x, 8, bank * z, Plank);
                }
            }
            // Mark both landings with paired lantern posts for cover.
            for x in [span - 2, span + 2] {
                for z in [13, 19] {
                    for y in 9..=11 {
                        put(x, y, bank * z, Beam);
                    }
                    put(x, 12, bank * z, Lamp);
                    put(x, 13, bank * z, team.block());
                }
            }
        }
    }
}
