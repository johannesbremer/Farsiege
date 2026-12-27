//! Crags: a high viaduct on one flank, a sheltered fir trail on the other.
use crate::{
    Team,
    world::{Block::*, Terrain},
};
use glam::ivec3;

pub(super) fn build(w: &mut Terrain, team: Team) {
    let sign = team.sign();
    let mut put = |x, y, z, b| w.populate(ivec3(sign * (20 + x), y, sign * z), b);
    for x in 0_i32..=70 {
        for z in -30_i32..=30 {
            let grain = (x * 37 + z * 53 + x * z * 7).rem_euclid(17);
            let edge = (25 + grain / 5 - z.abs()).min(x + 15 - z.abs()).min(81 - x - z.abs());
            if edge < 0 {
                continue;
            }

            // Overlapping ridgelines with long spurs descending towards the meadow.
            let mut top = 8;
            for (px, pz, summit) in [(56, -15, 44), (61, 2, 56), (52, 18, 38)] {
                let dx = (x - px).abs();
                let dz = (z - pz).abs();
                let slope = dx * 2 + dz + (dz - dx).max(0);
                top = top.max(summit - slope + grain / 4 - 2);
            }
            top = top.min(8 + (x - 35).max(0) * 2);
            for y in (6 - edge / 2).max(1)..=top {
                let b = if y >= 32 + grain / 2 && y >= top - 2 {
                    Tile
                } else if y == top && y < 19 {
                    Turf
                } else if y < 5 || (y + x / 3 + z / 5).rem_euclid(9) < 2 {
                    Basalt
                } else {
                    Stone
                };
                put(x, y, z, b);
            }
        }
    }

    // Stagger the firs so the low route has short sight lines and a clear running lane.
    for (x, z, height) in [(7, 18, 7), (15, 23, 9), (19, 15, 6), (27, 21, 8), (34, 16, 9)] {
        for h in 1..=height {
            if h >= 4 {
                let radius = ((height - h + 1) / 2).min(2);
                for dx in -radius..=radius {
                    for dz in -radius..=radius {
                        if dx * dx + dz * dz <= radius * radius + 1 {
                            put(x + dx, 8 + h, z + dz, Leaf);
                        }
                    }
                }
            }
            if h < height {
                put(x, 8 + h, z, Bark);
            }
        }
    }

    // Walk up from the base or run under the span between its stone piers.
    for x in 2_i32..=32 {
        let deck = 8 + ((32 - x) / 2).min(7);
        for z in -17..=-14 {
            if x % 8 == 3 || x >= 18 {
                for y in 9..deck {
                    put(x, y, z, if y == deck - 1 { Copper } else { Basalt });
                }
            }
            put(x, deck, z, if z == -14 || z == -17 { Beam } else { Plank });
            if z == -17 && x % 4 < 2 {
                put(x, deck + 1, z, team.block());
            }
        }
    }
}
