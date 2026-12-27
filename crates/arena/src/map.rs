//! Rotational symmetry gives each team the same flanks and sight lines.
use crate::{
    Arena, Mode, Team,
    world::{
        Block::{self, *},
        DECK, Facing, Terrain,
    },
};
use glam::{IVec3, ivec3};
mod caldera;
mod crags;
mod fjord;
mod highlands;
mod spires;
mod summit;

// Face out from the center island or across the gap from each team’s front edge.
pub fn emplacements(arena: Arena) -> [crate::Cannon; 2] {
    [-1, 1].map(|s| crate::Cannon {
        cell: if arena.front() == 0 {
            ivec3(10 * s, DECK + 1, 3 * s)
        } else {
            ivec3((1 - arena.front()) * s, DECK + 1, 13 * s)
        },
        yaw: if s > 0 { 0. } else { std::f32::consts::PI },
        pitch: 0.,
        reload: 0,
    })
}

pub fn generate(w: &mut Terrain, mode: Mode, arena: Arena) {
    match arena {
        Arena::Sunvault => sunvault(w),
        Arena::Breakwater => breakwater(w),
        _ => {
            for team in Team::ALL {
                match arena {
                    Arena::Crags => crags::build(w, team),
                    Arena::Fjord => fjord::build(w, team),
                    Arena::Caldera => caldera::build(w, team),
                    Arena::Spires => spires::build(w, team),
                    Arena::Highlands => highlands::build(w, team),
                    Arena::Summit => summit::build(w, team),
                    _ => unreachable!(),
                }
                for x in 23..=32 {
                    for z in -9..=9 {
                        w.populate(ivec3(team.sign() * (arena.front() + x), DECK, z), Basalt);
                    }
                }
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
        // A bare climbing wall on the outer pier. The neighbouring lane is open
        // for a competing stair bridge, and the roof ends well short of midfield.
        let side = team.sign();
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
        objective_room(w, arena, mode, team);
        if mode == Mode::Flag && arena.slots() >= 48 {
            // Short, breakable screens protect the first steps away from the stand.
            // Keep both the center and the outer stairs open for building.
            for (forward, lateral) in [(5, 3), (8, -3), (12, 3)] {
                for y in 1..=2 {
                    let at = c + ivec3(-side * forward, y - 2, side * lateral);
                    w.populate(at, if y == 1 { Beam } else { Plank });
                }
            }
        }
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
        w.populate(c - IVec3::Y * 2, Anchor);
        if mode == Mode::Core {
            w.populate(c, Anchor);
            w.populate(c - IVec3::Y, Copper);
            w.populate(c + IVec3::Y, Copper);
            for p in arena.vents(team) {
                w.populate(p, if team == Team::Tide { TideSeal } else { FlareSeal });
                w.populate(p - IVec3::Y, Stone);
                w.populate(p + IVec3::Y, dye);
            }
        }
    }
    for gun in emplacements(arena) {
        // Build down from deck level so the muzzle stays below rising bridges.
        let base = gun.cell - IVec3::Y;
        let rear = -IVec3::X * gun.cell.z.signum();
        for depth in 0..=2 {
            for z in -1..=1 {
                let top = base + rear * depth + IVec3::Z * z;
                w.populate(top, if depth == 0 || z != 0 { Copper } else { Plank });
                w.populate(top - IVec3::Y, Beam);
                for h in 1..=3 {
                    w.populate(top + IVec3::Y * h, Air);
                }
            }
        }
        // Link the small platform back to solid ground without widening the bridge lanes.
        let approach = base + rear * 3;
        w.populate(approach, Plank);
        w.populate(approach - IVec3::Y, Beam);
        for h in 2..=6 {
            for z in [-1, 1] {
                w.populate(base + IVec3::Z * z - IVec3::Y * h, Air);
            }
            w.populate(base - IVec3::Y * h, if h == 5 { Copper } else { Basalt });
            w.populate(base + rear - IVec3::Y * h, Stone);
        }
        w.populate(base, Bedrock);
        w.populate(gun.cell, Cannon);
    }
}

/// Leave an open approach from either spawn and a skylight for a water drop.
/// The canopies and shoulders are ordinary blocks that either side can reshape.
fn objective_room(w: &mut Terrain, arena: Arena, mode: Mode, team: Team) {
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
            if mode == Mode::Flag {
                w.populate(at(x, 14, side * 3), trim);
            }
        }
    }
    // A flag room has two lintels to climb or break. Reactors have a wider
    // opening to keep the long cannon sightline from the middle island clear.
    if mode == Mode::Flag {
        for x in [28, 33] {
            for z in -2..=2 {
                w.populate(at(x, 14, z), if z == 0 { Lamp } else { trim });
                w.populate(at(x, 13, z), if z == 0 { Copper } else { panel });
            }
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

/// A broken aerial dockyard. Every route has at least one gap that needs a build.
/// The central cannon line stays open. Side piers and crane arms create high flanks.
fn breakwater(w: &mut Terrain) {
    for x in -8i32..=8 {
        for z in -11i32..=11 {
            let b = z.abs();
            let a = x.abs();
            if a + b > 13 {
                continue;
            }
            let surface = if b <= 1 {
                Plank
            } else if b == 2 || a == 8 || a + b == 13 {
                Copper
            } else if (a + b) % 5 == 0 {
                Tile
            } else {
                Stone
            };
            w.populate(ivec3(x, 8, z), surface);
            w.populate(ivec3(x, 7, z), Beam);
            if a + b < 11 {
                for y in 4 + (a + b) / 4..=6 {
                    w.populate(ivec3(x, y, z), if y == 6 { Stone } else { Basalt });
                }
            }
        }
    }

    for team in Team::ALL {
        let s = team.sign();
        let dye = team.block();
        let at = |x, y, z| ivec3(x * s, y, z * s);
        // Striped hulls with a protected spawn at the stern.
        for x in 20i32..=44 {
            for z in -14i32..=14 {
                let b = z.abs();
                let edge = (x - 32).abs() + b;
                if edge > 21 {
                    continue;
                }
                let depth = if b < 5 {
                    6
                } else if b < 10 {
                    4
                } else {
                    2
                };
                for dy in 0..=depth {
                    let block = match dy {
                        0 if (36..=41).contains(&x) && b <= 6 => Basalt,
                        0 if b <= 1 || b > 9 => Plank,
                        0 if b == 2 || x % 6 == 0 => Copper,
                        0 if (28..=34).contains(&x) && b <= 4 => Tile,
                        0 if x <= 24 || b == 9 => Beam,
                        0 => Stone,
                        1 => dye,
                        2 => Tile,
                        _ if dy == depth => Basalt,
                        _ => Beam,
                    };
                    w.populate(at(x, DECK - dy, z), block);
                }
            }
        }
        // The central span ends seven blocks short of the other landing.
        for x in 16..=20 {
            for z in -2i32..=2 {
                w.populate(at(x, 8, z), if z.abs() == 2 { dye } else { Plank });
                if z.abs() == 2 {
                    w.populate(at(x, 7, z), Beam);
                }
            }
        }
        // Jump wells and deck outlines guide runners toward the four small pontoons.
        for f in [-1, 1] {
            for x in 9i32..=15 {
                for z in 8i32..=12 {
                    if (x - 12).abs() + (z - 10).abs() > 4 {
                        continue;
                    }
                    w.populate(at(x, 8, f * z), if z == 8 || z == 12 { Copper } else { Plank });
                    w.populate(at(x, 7, f * z), if x % 3 == 0 { Lamp } else { Beam });
                }
            }
            for x in 19..=25 {
                for z in 9..=11 {
                    w.populate(at(x, 8, z * f), if z == 10 { Plank } else { dye });
                }
            }
            // Small cover stacks flank the objective. Leave the seals themselves exposed.
            for x in 28..=30 {
                for z in 3..=4 {
                    w.populate(at(x, 9, f * z), Beam);
                    if x == 28 {
                        w.populate(at(x, 10, f * z), dye);
                    }
                }
            }
            // Lighthouse with a lit lantern room and a projecting observation deck.
            let base = at(40, 8, f * 8);
            for x in -3i32..=3 {
                for z in -3i32..=3 {
                    let r = x.abs() + z.abs();
                    for y in 0..=9 {
                        let top = y == 6 || y == 9;
                        if r > (if top { 4 } else { 3 }) || (x.abs().max(z.abs()) > 2 && !top) {
                            continue;
                        }
                        let block = if top {
                            Copper
                        } else if y >= 7 {
                            if x.abs() == 2 || z.abs() == 2 { if r == 3 { Beam } else { Lamp } } else { Lamp }
                        } else if y == 0 {
                            Basalt
                        } else if y == 3 || y == 4 {
                            dye
                        } else {
                            Tile
                        };
                        w.populate(base + ivec3(x, y, z), block);
                    }
                }
            }
            // A hanging load below each boom leaves a window for ranged attacks.
            for z in 5..=7 {
                for x in 24..=26 {
                    for y in 9..=14 {
                        let block = if y == 14 {
                            Copper
                        } else if y == 11 || y == 12 {
                            dye
                        } else {
                            Beam
                        };
                        w.populate(at(x, y, f * z), block);
                    }
                }
                for x in 14..=24 {
                    w.populate(
                        at(x, 14, f * z),
                        if z == 6 {
                            Plank
                        } else if x % 4 == 0 {
                            dye
                        } else {
                            Beam
                        },
                    );
                    if z == 6 && x >= 21 {
                        w.populate(at(x, x - 8, f * z), Copper);
                    }
                }
            }
            for y in 11..=13 {
                w.populate(at(16, y, f * 6), Basalt);
            }
            for x in 15..=17 {
                for z in 5..=7 {
                    w.populate(at(x, 10, f * z), if x == 16 { Lamp } else { Copper });
                }
            }
            w.populate(at(26, 8, f * 4), Spring);
            for x in 29..=37 {
                w.populate(at(x, 9, f * 13), if x % 3 == 0 { Copper } else { Beam });
            }
            for x in [24, 36] {
                for y in 0..=8 {
                    w.populate(at(x, y, f * 14), Water);
                }
                w.populate(at(x, 8, f * 13), Water);
            }
            for z in 3..=8 {
                w.populate(at(40, 14, f * z), if z == 3 { Lamp } else { Copper });
            }
        }
        // Neutral watch platforms on the centre island.
        for x in -3i32..=3 {
            for z in 5..=8 {
                w.populate(at(x, 13, z), if x.abs() == 3 { Copper } else { Plank });
                if x.abs() == 3 && (z == 5 || z == 8) {
                    for y in 9..=12 {
                        w.populate(at(x, y, z), if y == 12 { Lamp } else { Beam });
                    }
                }
            }
        }
        w.populate(at(0, 8, 4), Spring);
        for x in [-2, 2] {
            for y in 0..=8 {
                w.populate(at(x, y, 11), Water);
            }
        }
    }
}
