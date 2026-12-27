//! An island crowned by a horseshoe of fluted rock pinnacles.
use crate::{
    Team,
    world::{Block::*, Facing, Terrain},
};
use glam::ivec3;

fn summit(x: i32, z: i32) -> i32 {
    let mut height = 8;
    for (cx, cz, tip, slope) in [
        (48, -32, 38, 4),
        (58, -22, 57, 5),
        (69, -29, 46, 5),
        (72, -10, 64, 4),
        (79, 2, 76, 5),
        (67, 10, 51, 6),
        (70, 24, 68, 5),
        (56, 27, 44, 4),
        (46, 34, 32, 5),
    ] {
        let a = (x - cx).abs();
        let b = (z - cz).abs();
        // Broad talus slopes support a much steeper, faceted upper needle.
        let radius = a.max(b) + a.min(b) / 2;
        let rib = ((3 * a + 5 * b) % 7).min(radius);
        height = height.max(tip / 2 - radius).max(tip - slope * radius - rib);
    }
    height
}

pub(super) fn build(w: &mut Terrain, team: Team) {
    let side = team.sign();
    let mut put = |x, y, z, block| w.populate(ivec3(side * (40 + x), y, side * z), block);
    for x in 0i32..=94 {
        for z in -44i32..=44 {
            let edge = (x + 25 - z.abs()).min(44 - z.abs()).min(102 - x - z.abs() / 2);
            if edge < (x * 7 + z * 3).rem_euclid(5) {
                continue;
            }
            let top = summit(x, z);
            let bottom = 1 + (5 - edge).max(0);
            for y in bottom..=top {
                let rock = if y > 45 + (x + 3 * z).rem_euclid(7) {
                    Tile
                } else if y == top && y <= 19 {
                    Turf
                } else if y < 5 || (y + x / 3 - z / 4).rem_euclid(13) < 3 {
                    Basalt
                } else {
                    Stone
                };
                put(x, y, z, rock);
            }
        }
    }

    // Twin galleries with a stair at each end and alternating firing positions.
    for flank in [-1, 1] {
        let facing = if side * flank > 0 { Facing::South } else { Facing::North };
        for x in 1..=34 {
            for z in 20..=24 {
                put(x, 15, z * flank, if z == 24 { Copper } else { Plank });
                if x % 8 == 1 {
                    for y in 9..15 {
                        put(x, y, z * flank, if y == 13 { team.block() } else { Beam });
                    }
                    if z == 24 {
                        put(x, 16, z * flank, Beam);
                        put(x, 17, z * flank, Lamp);
                    }
                }
            }
            if x % 6 < 3 {
                put(x, 16, 20 * flank, team.block());
                put(x, 16, 24 * flank, Stone);
            }
        }
        for start in [4, 28] {
            for x in start..start + 3 {
                for rise in 1..=7 {
                    let z = (12 + rise) * flank;
                    put(x, 7 + rise, z, Beam);
                    put(x, 8 + rise, z, Stair(facing));
                }
                put(x, 16, 20 * flank, Air);
            }
        }
    }
}
