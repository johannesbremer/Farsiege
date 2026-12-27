//! Highlands — grazing terraces below a broken, snow-capped ridgeline.
use crate::{
    Team,
    world::{Block::*, Facing, Terrain},
};
use glam::ivec3;

/// Folded slopes have sharper faces across the ridge than along it.
fn summit(x: i32, z: i32) -> i32 {
    let mut height = 0;
    for (cx, cz, peak) in [(70, -34, 55), (85, -15, 73), (78, 4, 56), (89, 19, 84), (72, 35, 60)] {
        let dx = (x - cx).abs();
        let dz = (z - cz + (x - cx) / 3).abs();
        let spur = (dz + dx / 3) % 9;
        let fall = (dx * 7 / 4).max(dz * 2) + dx.min(dz) / 2 + spur.min(9 - spur);
        height = height.max(peak - fall);
    }
    height
}

pub(super) fn build(w: &mut Terrain, team: Team) {
    let s = team.sign();
    let at = |x, y, z| ivec3(s * (48 + x), y, s * z);
    for x in 0i32..=104 {
        for z in -52i32..=52 {
            let width = z.abs();
            // The broad lip splits into two high bridgeheads beside the main lane.
            let edge = (width - 43).max(0) + (x - 91).max(0);
            let ripple = (x * 7 + z * 3).rem_euclid(11) / 4;
            if edge + ripple > 11 || x < (width - 37).max(0) + (width - 45).max(0) {
                continue;
            }

            let terrace = (width - 13).clamp(0, 25) / 5;
            let ramp = (width - 14).clamp(0, 25) * 2 / 5;
            let trail = (10..=12).contains(&x) || (28..=30).contains(&x);
            let meadow = 8 + if trail { ramp } else { terrace * 2 };
            let peak = summit(x, z);
            let top = meadow.max(peak);
            let bottom = 1 + ((x - 56).abs() + width) / 20 + ripple / 2;
            for y in bottom..=top {
                let b = if y == bottom {
                    Basalt
                } else if y == top && y >= 48 + ripple * 3 {
                    Tile
                } else if y == top && y < 31 + ripple {
                    if trail && (14..=40).contains(&width) { Plank } else { Turf }
                } else if y > top - 3 && top < 31 {
                    Soil
                } else if (y + x / 5 + z / 7).rem_euclid(13) == 0 {
                    Basalt
                } else {
                    Stone
                };
                w.populate(at(x, y, z), b);
            }
            if trail && ramp > (width - 15).clamp(0, 25) * 2 / 5 {
                let dir = if z * s > 0 { Facing::South } else { Facing::North };
                w.populate(at(x, top, z), Stair(dir));
            }
        }
    }

    for side in [-1, 1] {
        // Fir groves frame the paths, with gaps for archers between their trunks.
        for (x, depth) in [
            (5, 23),
            (7, 33),
            (17, 26),
            (22, 38),
            (24, 19),
            (34, 33),
            (39, 17),
            (41, 28),
            (45, 37),
            (51, 22),
            (54, 8),
            (57, 34),
        ] {
            let z = depth * side;
            let ground = summit(x, z).max(8 + (depth - 13).clamp(0, 25) / 5 * 2);
            let height = 8 + (x + depth) % 5;
            for h in 1..=height {
                w.populate(at(x, ground + h, z), Bark);
            }
            for h in 4..=height + 1 {
                let radius = ((height + 1 - h) / 3 + h % 2).min(height + 1 - h);
                for dx in -radius..=radius {
                    for dz in -radius..=radius {
                        if dx.abs() + dz.abs() <= radius + 1 && (dx != 0 || dz != 0 || h > height) {
                            let p = at(x + dx, ground + h, z + dz);
                            if w.get(p) == Air {
                                w.populate(p, Leaf);
                            }
                        }
                    }
                }
            }
        }
        // Low stone sheepfolds double as broken parapets on the upper terrace.
        for x in 13..=27 {
            if !(18..=21).contains(&x) {
                for y in 19..=19 + i32::from(x % 3 == 0) {
                    w.populate(at(x, y, 41 * side), Stone);
                }
            }
        }
    }
}
