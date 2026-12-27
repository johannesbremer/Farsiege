//! A broken volcanic rim with two stepped approaches across the cooled lava field.
use crate::{
    Team,
    world::{Block::*, DECK, Terrain},
};
use glam::ivec3;

pub(super) fn build(w: &mut Terrain, team: Team) {
    for x in 0_i32..=86 {
        for z in -38_i32..=38 {
            let side = z.abs();
            // The higher western shelf juts out farther over the void.
            let noise = (x * 31 + z * 43 + x * z * 7).rem_euclid(17);
            let edge = (x - 48).abs() + side + noise / 4;
            if side > 12 && (edge > 72 || (x < 6 && z > 18 + x)) {
                continue;
            }

            let height = if x <= 35 && side <= 12 {
                DECK
            } else if x < 42 {
                // Both shelves can be walked up from the base. Short rows of
                // columns separate the outer route from the exposed inner one.
                let shelf = (side - 12).clamp(0, if z < 0 { 14 } else { 8 }) / 2;
                let cover =
                    if (20..=22).contains(&side) && (x + side / 2) % 10 < 5 { 2 + noise % 3 } else { 0 };
                DECK + shelf + cover
            } else {
                let radius = ((x - 66).pow(2) + (z + 3).pow(2)).isqrt();
                let ribs = ((x / 3 + z.div_euclid(3) * 7).rem_euclid(5) - 2) * 2;
                // The near lip has collapsed, exposing the hot bowl from midfield.
                let lip = 61 - 2 * (radius - 9).abs() - (62 - x).max(0) * 2 + ribs + noise / 5;
                let cone = if radius < 8 { (lip - (8 - radius) * 3).max(36) } else { lip };
                let spire = 48 - (x - 58).abs() * 2 - (side - 26).abs() * 2 + ribs;
                cone.max(spire).clamp(DECK, 68)
            };

            let seam = z + 3 - (x / 4 % 6 - 3).abs() * 2;
            let hot = x >= 42 && (seam.abs() <= 1 || (x - 66).pow(2) + (z + 3).pow(2) < 49);
            let bottom = 1 + (edge - 54).clamp(0, 15) / 3;
            for y in bottom..=height {
                let block = if hot && y >= height - 2 {
                    if noise % 3 == 0 { Copper } else { Lamp }
                } else if y == bottom {
                    Basalt
                } else if y == height && x < 42 && side <= 12 {
                    if side == 12 && x % 4 == 0 { Copper } else { Turf }
                } else if y >= height - 1 && x < 42 {
                    if noise < 3 { Soil } else { Stone }
                } else if (y + x / 5 + side / 4) % 11 < 2 {
                    Copper
                } else if y < height - 3 && x >= 42 {
                    Basalt
                } else {
                    Stone
                };
                w.populate(ivec3(team.sign() * (32 + x), y, team.sign() * z), block);
            }
        }
    }
}
