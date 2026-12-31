//! Original-scale terrain from scripts/import-worlds.py. Keep gameplay fixtures
//! separate so changing a flag or spawn doesn't require re-exporting the world.
use super::*;

pub(super) const MATERIALS: &[Block] = &[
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
    Water,
    Bark,
    Leaf,
    Bloom,
    Lamp,
    Stair(Facing::East),
    Stair(Facing::West),
    Stair(Facing::South),
    Stair(Facing::North),
    Ladder(Facing::East),
    Ladder(Facing::West),
    Ladder(Facing::South),
    Ladder(Facing::North),
    Iron,
    Glass,
    Marble,
    Slate,
    Patina,
    Cedar,
    Fluted,
    Brick,
];

pub(super) fn build(w: &mut Terrain, arena: Arena) {
    let data: &[u8] = match arena {
        Arena::Highlands => include_bytes!("highlands.rle"),
        Arena::Summit => include_bytes!("summit.rle"),
        _ => unreachable!(),
    };
    let b = arena.bounds();
    let mut cursor = 0;
    let (runs, remainder) = data.as_chunks::<2>();
    assert!(remainder.is_empty());
    for &pair in runs {
        let run = u16::from_le_bytes(pair);
        let block = MATERIALS[(run & 31) as usize];
        let block = match (arena, block) {
            (Arena::Summit, Tide | Flare) => Marble,
            _ => block,
        };
        let end = cursor + i32::from(run >> 5) + 1;
        if block != Air {
            for i in cursor..end {
                let row = i / (2 * b.x);
                w.populate(ivec3(i % (2 * b.x) - b.x, row / (2 * b.z), row % (2 * b.z) - b.z), block);
            }
        }
        cursor = end;
    }

    super::scenery(w, arena);
    for id in 0..arena.slots() {
        let feet = crate::world::cell(arena.spawn(id));
        w.populate(feet - IVec3::Y, Basalt);
        w.populate(feet, Air);
        w.populate(feet + IVec3::Y, Air);
    }
    for at in arena.objective_cells() {
        for dx in -2..=2 {
            for dz in -2..=2 {
                let floor = at + ivec3(dx, -2, dz);
                w.populate(floor - IVec3::Y, Bedrock);
                w.populate(
                    floor,
                    if dx == 0 && dz == 0 {
                        Anchor
                    } else if dx.abs() == 2 && dz.abs() == 2 {
                        Lamp
                    } else {
                        Tile
                    },
                );
                for h in 1..=4 {
                    w.populate(floor + IVec3::Y * h, Air);
                }
            }
        }
    }
}
