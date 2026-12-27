//! Summit's glacial cirque and two sheltered, switchback approaches.
use crate::{
    Team,
    world::{Block::*, Terrain},
};
use glam::ivec3;

fn ridge(x: i32, z: i32) -> i32 {
    // Fold diagonal facets into each peak. The offset spurs overlap down to the valley.
    let mut height = 0;
    for (cx, cz, top, slope) in [
        (100, -3, 96, 7),
        (91, 15, 71, 8),
        (80, -12, 62, 9),
        (92, -38, 79, 7),
        (102, 39, 85, 7),
        (77, 42, 57, 8),
        (64, -44, 49, 8),
        (54, 51, 36, 8),
        (37, -42, 29, 8),
    ] {
        let dx = (x - cx).abs();
        let dz = (z - cz).abs();
        let distance = dx.max(dz) * 4 + dx.min(dz) * 2;
        let fluting = ((3 * x + 7 * z).rem_euclid(43) - 21).abs() / 4;
        height = height.max(top - distance * slope / 16 - fluting.min(distance / 6));
    }
    height
}

pub(super) fn build(w: &mut Terrain, team: Team) {
    let point = |x, y, z| ivec3(team.sign() * (60 + x), y, team.sign() * z);
    for x in 0i32..=120 {
        for z in -62i32..=62 {
            let side = z.abs();
            // The promontories end at different depths, leaving a broad front for bridging.
            let edge = (62 - side).min(120 - x).min(x + 2 - (side - 25).max(0) / 2);
            let grain = (x * 37 + z * 53 + x * z * 3).rem_euclid(17);
            if edge < (grain / 7) + ((side + x - 145).max(0) / 2) {
                continue;
            }
            let trail = 22 + ((x % 28) - 14).abs() / 2;
            let path = (side - trail).abs() <= 2 && x < 58;
            let foothill = ((side - 12).max(0) + (x - 35).max(0)) / 5;
            let mut top = (8 + foothill).max(ridge(x, z));
            if path {
                top = 8 + x / 7;
            }
            if x <= 35 && side <= 12 {
                top = 8;
            }
            let bottom = (7 - edge / 2 - grain / 6).max(1);
            let snow = 53 + grain / 3 - (z + 2 * x).rem_euclid(23) / 2;
            for y in bottom..=top {
                let b = if y >= snow && top - y < 3 {
                    Tile
                } else if y == top && path {
                    Plank
                } else if top < 23 && y == top {
                    Turf
                } else if top < 23 && y >= top - 2 {
                    Soil
                } else if y <= bottom + 1 || (y + x / 3 - z / 4).rem_euclid(17) < 3 {
                    Basalt
                } else {
                    Stone
                };
                w.populate(point(x, y, z), b);
            }
        }
    }

    // Stagger the pines on either side of the trails, leaving clear lanes through the trees.
    for (x, z) in [
        (8, 17),
        (18, 19),
        (25, 16),
        (39, 18),
        (49, 17),
        (19, 34),
        (31, 37),
        (12, -16),
        (24, -18),
        (32, -17),
        (45, -19),
        (52, -16),
        (18, -35),
        (26, -36),
    ] {
        let Some(y) = (8..=24).rev().find(|&y| w.get(point(x, y, z)) == Turf) else { continue };
        let crown = y + 7 + x % 4;
        for h in y + 1..=crown {
            let radius = match crown - h {
                0 => 0,
                1..=2 => 1,
                3..=5 => 2,
                _ => continue,
            };
            for a in -radius..=radius {
                for b in -radius..=radius {
                    if a * a + b * b <= radius * radius + 1 {
                        w.populate(point(x + a, h, z + b), Leaf);
                    }
                }
            }
        }
        for h in y + 1..crown {
            w.populate(point(x, h, z), Bark);
        }
    }
    // Lantern gates mark the two high routes even when viewed from the opposite island.
    for flank in [-1, 1] {
        for x in [9, 30, 51] {
            let z = (22 + ((x % 28i32) - 14).abs() / 2) * flank;
            let y = 8 + x / 7;
            for dz in [-3, 3] {
                for h in 8..=y + 4 {
                    w.populate(point(x, h, z + dz), Beam);
                }
                w.populate(point(x, y + 5, z + dz), Lamp);
            }
            for dz in -4..=4 {
                w.populate(point(x, y + 6, z + dz), team.block());
            }
        }
    }
}
