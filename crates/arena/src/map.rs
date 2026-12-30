//! Rotational symmetry gives each team the same flanks and sight lines.
use crate::{
    Arena, Team,
    world::{
        Block::{self, *},
        DECK, Facing, Terrain,
    },
};
use glam::{IVec3, ivec3};
mod fjord;
mod imported;

/// Keep the low guns first so bridge-building bots can find their usual batteries.
pub fn emplacements(arena: Arena) -> Vec<crate::Cannon> {
    if arena == Arena::Breakwater {
        let mut guns = Vec::new();
        // Alternate teams for each gun. The inner batteries cover the boarding lanes.
        for (x, y, ports) in [
            (9, 9, &[-4, 4, -9, 9, -15, 15, 21, 27][..]),
            (37, 9, &[-4, 4, -9, 9, -15, 15, 21, 27]),
            (9, 6, &[-12, -6, 0, 6, 12, 18, 24]),
            (37, 6, &[-12, -6, 0, 6, 12, 18, 24]),
        ] {
            for &z in ports {
                for s in [1, -1] {
                    guns.push(crate::Cannon {
                        cell: ivec3(s * x, y, s * z),
                        yaw: if (x == 9) == (s > 0) { std::f32::consts::PI } else { 0. },
                        pitch: 0.,
                        reload: 0,
                    });
                }
            }
        }
        return guns;
    }
    // The compact arenas retain a deck gun for shooting below bridges.
    // The other land maps use the two forward flanks instead.
    let sites = match arena {
        Arena::Sunvault => [(18, DECK + 1, -3), (20, 19, 10)],
        Arena::Crags => [(19, DECK + 1, -13), (24, 20, 18)],
        Arena::Fjord => [(25, DECK + 1, -13), (27, 28, 23)],
        Arena::Caldera => [(36, 19, 23), (33, 25, -23)],
        Arena::Spires => [(43, 16, 22), (42, 21, -22)],
        Arena::Highlands => [(19, 36, -24), (19, 36, 24)],
        Arena::Summit => [(33, 20, -18), (33, 20, 18)],
        Arena::Breakwater => unreachable!(),
    };
    sites
        .into_iter()
        .flat_map(|(x, y, z)| {
            [1, -1].map(|s| crate::Cannon {
                cell: ivec3(s * x, y, s * z),
                yaw: if s < 0 { 0. } else { std::f32::consts::PI },
                pitch: 0.,
                reload: 0,
            })
        })
        .collect()
}

pub fn generate(w: &mut Terrain, arena: Arena) {
    if arena.imported() {
        imported::build(w, arena);
    } else {
        procedural(w, arena);
    }
    guns(w, arena);
}

fn procedural(w: &mut Terrain, arena: Arena) {
    match arena {
        Arena::Sunvault => sunvault(w),
        Arena::Breakwater => (),
        Arena::Fjord => {
            for team in Team::ALL {
                fjord::build(w, team);
            }
        }
        Arena::Crags | Arena::Caldera | Arena::Spires => (),
        _ => unreachable!(),
    }
    scenery(w, arena);
    // Keep the entire respawn pad blast-proof, including the edge of the stairs.
    for team in Team::ALL {
        let (start, end, half) = arena.spawn_pad();
        for x in start..=end {
            for z in -half..=half {
                w.populate(ivec3(team.sign() * x, DECK, z), Basalt);
            }
        }
    }
    for team in Team::ALL {
        let dye = team.block();
        let c = arena.objective(team);
        for at in arena.iron_nodes(team) {
            w.populate(at, Iron);
            if at.y == DECK + 1 {
                w.populate(at - IVec3::Y, Copper);
            }
        }
        let side = team.sign();
        if arena != Arena::Breakwater {
            // A bare climbing wall on the outer pier. The neighbouring lane is open
            // for a competing stair bridge, and the roof ends well short of midfield.
            for z in 10..=11 {
                for y in DECK..=16 {
                    let b = if y == 16 || y == DECK {
                        Copper
                    } else if z == 11 {
                        Beam
                    } else if y == 12 || y == 13 {
                        dye
                    } else {
                        Tile
                    };
                    w.populate(ivec3((18 + arena.offset()) * side, y, z * side), b);
                }
                for x in 15..18 {
                    w.populate(
                        ivec3((x + arena.offset()) * side, 16, z * side),
                        if z == 10 { Plank } else { dye },
                    );
                }
                w.populate(ivec3((16 + arena.offset()) * side, 15, z * side), Beam);
                w.populate(ivec3((16 + arena.offset()) * side, 14, z * side), Lamp);
            }
        }
        // Digging the surface around either objective exposes a permanent socket floor.
        for x in -4..=4 {
            for z in -4..=4 {
                let top = c + ivec3(x, -2, z);
                w.populate(top - IVec3::Y, Bedrock);
                if w.get(top).breakable() {
                    let trim = (x.abs() == 4 && z.abs() == 4) || (x.abs() == 2 && z.abs() == 2);
                    w.populate(top, if trim { Copper } else { Tile });
                }
            }
        }
        if arena == Arena::Sunvault {
            objective_room(w, arena, team);
        }
        if arena == Arena::Spires {
            // Short, breakable screens protect the first steps away from the stand.
            // Keep both the center and the outer stairs open for building.
            for (forward, lateral) in [(5, 3), (8, -3), (12, 3)] {
                for y in 1..=2 {
                    let at = c + ivec3(-side * forward, y - 2, side * lateral);
                    w.populate(at, if y == 1 { Beam } else { Plank });
                }
            }
        }
        if arena == Arena::Sunvault {
            // The last six metres rise toward midfield on both mirrored flanks.
            for flank in [-1, 1] {
                for z in [6, 7] {
                    for rise in 1..=6 {
                        let x = 33 + arena.offset() - rise;
                        let step = ivec3(side * x, DECK + rise, side * flank * z);
                        let dir = if side > 0 { Facing::West } else { Facing::East };
                        w.populate(step - IVec3::Y, Beam);
                        w.populate(step, Stair(dir));
                        for h in 1..=3 {
                            w.populate(step + IVec3::Y * h, Air);
                        }
                    }
                    for x in 23..=26 {
                        let deck = ivec3(side * (x + arena.offset()), 14, side * flank * z);
                        w.populate(deck, Plank);
                        for h in 1..=3 {
                            w.populate(deck + IVec3::Y * h, Air);
                        }
                    }
                }
            }
        }
        w.populate(c - IVec3::Y * 2, Anchor);
    }
}

fn guns(w: &mut Terrain, arena: Arena) {
    for gun in emplacements(arena) {
        // Build down from deck level so the muzzle stays below rising bridges.
        let base = gun.cell - IVec3::Y;
        if arena == Arena::Breakwater {
            // Cut the port through the bulwark. The ceiling stays intact below decks.
            let inward = if gun.cell.x.abs() == 9 { 1 } else { -1 };
            let rear = IVec3::X * gun.cell.x.signum() * inward;
            for depth in 0..=3 {
                let p = base + rear * depth;
                for h in 1..=2 {
                    w.populate(p + IVec3::Y * h, Air);
                }
                w.populate(p, if depth == 0 { Bedrock } else { Plank });
            }
            w.populate(gun.cell, Cannon);
            continue;
        }
        let rear = IVec3::X * gun.cell.x.signum();
        for depth in 0..=2 {
            for z in -1..=1 {
                let top = base + rear * depth + IVec3::Z * z;
                w.populate(top, if depth == 0 || z != 0 { Copper } else { Plank });
                // Let Fjord's river pass under the overhanging deck.
                if w.get(top - IVec3::Y) != Water {
                    w.populate(top - IVec3::Y, Beam);
                }
                for h in 1..=3 {
                    w.populate(top + IVec3::Y * h, Air);
                }
            }
        }
        // Link the small platform back to solid ground without widening the bridge lanes.
        let approach = base + rear * 3;
        w.populate(approach, Plank);
        w.populate(approach - IVec3::Y, Beam);
        for h in 1..=3 {
            w.populate(approach + IVec3::Y * h, Air);
        }
        if gun.cell.y == DECK + 1 {
            for h in 2..=6 {
                for z in [-1, 1] {
                    w.populate(base + IVec3::Z * z - IVec3::Y * h, Air);
                }
                w.populate(base - IVec3::Y * h, if h == 5 { Copper } else { Basalt });
                w.populate(base + rear - IVec3::Y * h, Stone);
            }
        }
        w.populate(base, Bedrock);
        w.populate(gun.cell, Cannon);
    }
}

/// Leave an open approach from either spawn and a skylight for a water drop.
/// The canopies and shoulders are ordinary blocks that either side can reshape.
fn objective_room(w: &mut Terrain, arena: Arena, team: Team) {
    let sign = team.sign();
    let at = |x, y, z| ivec3(sign * (x + arena.offset()), y, z);
    let trim = team.block();
    let panel = if arena == Arena::Sunvault { Tile } else { Plank };
    for side in [-1, 1] {
        let wall = |x, y| at(x, y, side * 5);
        for x in 28..=33 {
            if x == 28 || x == 33 {
                for y in 9..=13 {
                    let b = match y {
                        9 | 12 => Copper,
                        11 => trim,
                        _ => Beam,
                    };
                    w.populate(wall(x, y), b);
                }
                w.populate(at(x, 12, side * 4), Lamp);
                w.populate(at(x, 13, side * 3), trim);
            } else if x == 29 || x == 32 {
                for y in 9..=10 {
                    w.populate(wall(x, y), panel);
                }
                w.populate(wall(x, 12), panel);
            }
            w.populate(wall(x, 13), if x == 31 { Lamp } else { trim });
            w.populate(wall(x, 14), if x == 28 || x == 33 { Lamp } else { Copper });
            w.populate(at(x, 13, side * 4), Beam);
            w.populate(at(x, 14, side * 4), panel);
            w.populate(at(x, 14, side * 3), trim);
        }
    }
    for x in [28, 33] {
        for z in -2..=2 {
            w.populate(at(x, 14, z), if z == 0 { Lamp } else { trim });
            w.populate(at(x, 13, z), if z == 0 { Copper } else { panel });
        }
    }
}

fn sunvault(w: &mut Terrain) {
    for x in -45i32..=45 {
        for z in -19i32..=19 {
            let a = x.abs();
            let b = z.abs();
            let jitter = ((x * x * 7 + z * z * 13 + x * z * 15) % 17).abs();
            let base = ((a - 32).pow(2) * 5 + b * b * 3) < 805 + jitter * 4;
            let hub = x * x * 5 + z * z * 3 < 403 + jitter * 3;
            let wing = (12..=16).contains(&a) && (a - 14).pow(2) + (b - 12).pow(2) < 16 + jitter / 4;
            if base || hub || wing {
                // Leave a full playable deck, then taper the island into uneven stone keels.
                let thickness = if wing {
                    5 - ((a - 14).pow(2) + (b - 12).pow(2)) / 6
                } else if hub {
                    7 - (x * x * 5 + z * z * 3) / 86
                } else {
                    8 - ((a - 32).pow(2) * 5 + b * b * 3) / 144
                }
                .max(3);
                for dy in 0..=thickness {
                    let p = ivec3(x, DECK - dy, z);
                    let block = match dy {
                        0 if (36..=41).contains(&a) && b <= 6 => Basalt,
                        0 if b < 2 || (a >= 23 && b <= 10 && (a - 31).abs() <= 1) => {
                            if (a + b) % 6 == 0 {
                                Copper
                            } else {
                                Tile
                            }
                        }
                        0 if base && (a - 31).abs() <= 4 && b <= 4 => Tile,
                        0 if a == 0 || (a + b <= 5 && b >= 2) => Stone,
                        0 => Turf,
                        1 if b >= 2 => Soil,
                        1 => Beam,
                        _ if dy <= thickness - 1 - jitter % 3 => Stone,
                        _ if dy == thickness - jitter % 3 => Basalt,
                        _ => Air,
                    };
                    w.populate(p, block);
                }
            }
        }
    }

    for team in Team::ALL {
        let s = team.sign();
        let dye = team.block();
        let at = |x, y, z| ivec3(s * x, y, s * z);

        // Two opposing bridgeheads. The outer routes start with short broken trestles.
        for x in [7, 8, 9, 10, 11, 18, 19, 20, 21] {
            for z in -1i32..=1 {
                let block = if z == 0 {
                    Plank
                } else if x % 4 == 0 {
                    Copper
                } else {
                    Beam
                };
                w.populate(at(x, DECK, z), block);
            }
            if x % 4 == 0 {
                for z in [-2, 2] {
                    w.populate(at(x, DECK, z), dye);
                    w.populate(at(x, DECK - 1, z), Beam);
                }
            }
        }
        for f in [-1, 1] {
            for x in [6, 7, 19, 20, 21, 22, 23, 24] {
                for z in 8..=10 {
                    w.populate(at(x, DECK, z * f), if z == 9 { Plank } else { Beam });
                    if x % 3 == 0 {
                        w.populate(at(x, DECK - 1, z * f), Stone);
                    }
                }
            }
            // Two-tone gatehouses with arch cutouts, battlements and copper finials.
            tower(w, at(25, DECK, f * 6), 5, dye);
            tower(w, at(40, DECK, f * 8), 8, dye);
            for x in 26..=30 {
                w.populate(at(x, 9, f * 7), Stone);
                if x % 2 == 0 {
                    w.populate(at(x, 10, f * 7), Tile);
                }
            }
            for z in 2..=4 {
                w.populate(at(25, 13, f * z), Tile);
                w.populate(at(25, 14, f * z), dye);
                if z == 4 {
                    w.populate(at(25, 12, f * z), Stone);
                }
            }
            for x in 19..=23 {
                for z in 5..=7 {
                    let b = if z == 6 {
                        Plank
                    } else if x == 19 {
                        dye
                    } else {
                        Beam
                    };
                    w.populate(at(x, 14, f * z), b);
                }
                if x >= 21 {
                    w.populate(at(x, 13, f * 6), Copper);
                }
            }
            for x in 0..=7 {
                for z in 5..=6 {
                    let b = if z == 5 {
                        Tile
                    } else if x == 7 {
                        Copper
                    } else {
                        Plank
                    };
                    w.populate(at(x, 14, f * z), b);
                }
            }
            for (x, z) in [(7, 6), (19, 7)] {
                w.populate(at(x, 13, f * z), Beam);
                w.populate(at(x, 12, f * z), Lamp);
            }
            // Jump wells beside the front towers can launch raiders onto the roofs.
            w.populate(at(26, DECK, f * 3), Spring);
            for z in 2..=6 {
                w.populate(at(40, 16, f * z), Beam);
                w.populate(at(40, 17, f * z), dye);
            }
            // A smaller arch on the crown island. Its roof can be reached from the inner wells.
            for x in 2..=4 {
                for y in 9..=14 {
                    if x != 3 && y < 13 {
                        continue;
                    }
                    let b = if y == 14 {
                        Copper
                    } else if y == 10 {
                        Beam
                    } else {
                        Tile
                    };
                    w.populate(at(x, y, f * 5), b);
                }
            }
            for x in 0..=2 {
                w.populate(at(x, 14, f * 5), Tile);
            }
            for y in 0..=8 {
                w.populate(at(33, y, f * 16), Water);
                w.populate(at(14, y, f * 16), Water);
            }
            for z in 14..16 {
                w.populate(at(33, 8, f * z), Water);
                for x in [32, 34] {
                    w.populate(at(x, 8, f * z), Copper);
                }
            }
            tree(w, at(34, 9, 12 * f), if f > 0 { Bloom } else { Leaf });
            tree(w, at(14, 9, 13 * f), Leaf);
            for x in 29..=33 {
                w.populate(at(x, DECK, 5 * f), if x == 31 { Copper } else { dye });
            }
        }
        for z in -1..=1 {
            w.populate(at(25, 14, z), if z == 0 { Lamp } else { Tile });
            w.populate(at(40, 17, z), Copper);
            w.populate(at(40, 18, z), dye);
        }
        w.populate(at(0, DECK, 7), Spring);
    }
}

fn tower(w: &mut Terrain, base: IVec3, height: i32, dye: Block) {
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let r = x.abs().max(z.abs());
            for y in 0..=height + 1 {
                let block = if y == 0 {
                    Stone
                } else if r < 2 {
                    if y == height { Copper } else { Tile }
                } else if x.abs() + z.abs() == 4 {
                    if y == height + 1 { Lamp } else { Beam }
                } else if y == height || y == 2 {
                    dye
                } else if y < height || x * z == 0 {
                    if y == height - 1 { Copper } else { Tile }
                } else {
                    continue;
                };
                w.populate(base + ivec3(x, y, z), block);
            }
        }
    }
}

fn tree(w: &mut Terrain, base: IVec3, leaves: Block) {
    for y in 0..5 {
        w.populate(base + IVec3::Y * y, Bark);
    }
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            for y in 3..=6 {
                if x * x + z * z + (y - 4) * (y - 4) <= 5 && (x != 0 || z != 0 || y > 4) {
                    w.populate(base + ivec3(x, y, z), leaves);
                }
            }
        }
    }
}

/// Stamp the positive half of the arena before installing gameplay fixtures.
/// Each record stores x, y, biased z, horizontal run length and world material ID.
fn scenery(w: &mut Terrain, arena: Arena) {
    let data: &[u8] = match arena {
        Arena::Sunvault => include_bytes!("map/scenery/sunvault.bin"),
        Arena::Breakwater => include_bytes!("map/scenery/breakwater.bin"),
        Arena::Crags => include_bytes!("map/scenery/crags.bin"),
        Arena::Fjord => include_bytes!("map/scenery/fjord.bin"),
        Arena::Caldera => include_bytes!("map/scenery/caldera.bin"),
        Arena::Spires => include_bytes!("map/scenery/spires.bin"),
        Arena::Highlands => include_bytes!("map/scenery/highlands.bin"),
        Arena::Summit => include_bytes!("map/scenery/summit.bin"),
    };
    let (runs, rest) = data.as_chunks::<5>();
    assert!(rest.is_empty());
    for &[start, y, z, length, material] in runs {
        let block = imported::MATERIALS[material as usize];
        let opposite = match block {
            Stair(d) => Stair(Facing::from_dir(-d.dir().as_vec3())),
            Ladder(d) => Ladder(Facing::from_dir(-d.dir().as_vec3())),
            Tide => Flare,
            Flare => Tide,
            _ => block,
        };
        for x in start..start + length {
            let at = ivec3(i32::from(x), i32::from(y), i32::from(z) - 128);
            w.populate(at, block);
            w.populate(ivec3(-at.x, at.y, -at.z), opposite);
        }
    }
}
