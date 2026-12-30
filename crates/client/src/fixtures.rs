//! Fixed scenarios for testing movement, crafting and combat with real controls.
use bevy::prelude::*;
use rift_arena::{
    Arena, DIVE_TICKS, Effect, Event, Flag, Game, HZ, Input, Item,
    world::{Block, center},
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drill {
    #[default]
    Free,
    Bridge,
    Drop,
    Cannon,
    Rig,
    Defend,
    Gear,
    Ladder,
    Skyway,
    Trench,
}

impl Drill {
    pub const ALL: [Self; 10] = [
        Self::Free,
        Self::Bridge,
        Self::Drop,
        Self::Cannon,
        Self::Rig,
        Self::Defend,
        Self::Gear,
        Self::Ladder,
        Self::Skyway,
        Self::Trench,
    ];
    pub fn begin(self, arena: Arena) -> Game {
        let mut game = if self == Self::Skyway {
            let mut duel = Game::practice_with_players(arena, 2);
            duel.state.players[1].pos = vec3(9.5, 9., 0.5);
            duel
        } else {
            Game::practice_on(arena)
        };
        // The channel has no central island. Give the scripted drills their own
        // practice floor, without adding a crossing to free play or matches.
        if arena == Arena::Breakwater && matches!(self, Self::Drop | Self::Rig | Self::Ladder) {
            for x in -2..=7 {
                for z in -2..=2 {
                    game.terrain.set(ivec3(x, 8, z), Block::Plank);
                }
            }
        }
        let p = &mut game.state.players[0];
        let mut aim = Input::default();
        match self {
            Self::Free => return game,
            Self::Gear => {
                p.pos.z = -4.5;
                p.item = Item::Axe;
                aim.look(center(arena.iron_nodes(rift_arena::Team::Tide)[0]) - p.eye());
            }
            Self::Ladder => {
                for z in -2..=2 {
                    for y in 9..=14 {
                        let b = if z == 0 {
                            Block::Tide
                        } else if y == 14 {
                            Block::Copper
                        } else {
                            Block::Tile
                        };
                        game.terrain.set(ivec3(3, y, z), b);
                    }
                    for x in 4..=7 {
                        game.terrain.set(ivec3(x, 14, z), Block::Plank);
                    }
                }
                p.pos = vec3(0.5, 9., 0.5);
                p.item = Item::Ladder;
                aim.look(vec3(2.5, -1.08, 0.));
            }
            Self::Skyway => {
                for x in 10..=12 {
                    for z in -1..=1 {
                        game.terrain.set(ivec3(x, 8, z), Block::Plank);
                    }
                }
                for z in -2i32..=2 {
                    for x in -12..=-9 {
                        game.terrain.set(ivec3(x, 14, z), if z == 0 { Block::Plank } else { Block::Tide });
                    }
                    for x in 5i32..=9 {
                        let r = (x - 7).abs().max(z.abs());
                        let b = match r {
                            0 => Block::Lamp,
                            1 => Block::Tide,
                            _ => Block::Copper,
                        };
                        game.terrain.set(ivec3(x, 8, z), b);
                    }
                }
                p.pos = vec3(-8.5, 15., 0.5);
                p.item = Item::Stair;
                aim.look(vec3(1., -0.85, 0.));
            }
            Self::Trench => {
                let at = arena.objective(rift_arena::Team::Tide) + ivec3(0, -2, 3);
                p.pos = center(at) + vec3(0., 0.5, 1.);
                p.item = Item::Axe;
                aim.look(center(at) - p.eye());
            }
            Self::Bridge => {
                for z in -1..=1 {
                    for x in 7..=9 {
                        game.terrain.set(ivec3(x, 8, z), Block::Plank);
                    }
                }
                for x in 10..=16 {
                    for z in -3..=3 {
                        for y in 0..=8 {
                            game.terrain.set(ivec3(x, y, z), Block::Air);
                        }
                    }
                }
                for z in -1..=1 {
                    game.terrain.set(ivec3(17, 8, z), Block::Tide);
                }
                p.pos = vec3(8.5, 9., 0.5);
                p.item = Item::Brick;
                aim.look(vec3(1., -0.8, 0.));
            }
            Self::Drop => {
                for x in -5..=0 {
                    for z in -1..=1 {
                        game.terrain.set(ivec3(x, 26, z), if z == 0 { Block::Plank } else { Block::Tide });
                    }
                }
                p.pos = vec3(0.1, 27., 0.5);
                p.item = Item::Bucket;
                aim.look(vec3(0.94, -1., 0.));
            }
            Self::Cannon => {
                let at = game.state.cannons[1].cell;
                p.pos = center(at) - vec3(2., 0.5, 0.);
                p.item = Item::Tnt;
                for y in 9..=12 {
                    for z in -2..=2 {
                        let b = if y == 10 && z == 0 { Block::Lamp } else { Block::Flare };
                        game.terrain.set(ivec3(at.x + 12, y, at.z + z), b);
                    }
                }
                aim.look(Vec3::X);
            }
            Self::Rig => {
                p.pos = vec3(0.5, 9., 0.5);
                p.item = Item::Bucket;
                game.terrain.set(ivec3(2, 8, 0), Block::Tide);
                game.terrain.set(ivec3(4, 9, 0), Block::Flare);
                aim.look(vec3(2., -1.59, 0.));
            }
            Self::Defend => {
                p.pos = vec3(-20.5, 9., 0.5);
                let flag = vec3(-27.5, 9., 0.5);
                game.state.flags[0] = Flag::Dropped(flag, (HZ * 15) as u16);
                aim.look(flag + Vec3::Y - p.eye());
            }
        }
        p.yaw = aim.yaw;
        p.pitch = aim.pitch;
        game
    }

    pub fn complete(self, game: &Game, events: &[Event]) -> bool {
        let p = &game.state.players[0];
        if !p.alive() {
            return false;
        }
        match self {
            Self::Free => false,
            Self::Gear => p.pack.blade || p.pack.axe || p.pack.plate,
            Self::Ladder => {
                p.grounded
                    && p.pos.x > 3.
                    && p.pos.y >= 15.
                    && (9..=14)
                        .filter(|&y| matches!(game.terrain.get(ivec3(2, y, 0)), Block::Ladder(_)))
                        .count()
                        >= 5
            }
            Self::Trench => {
                game.terrain.get(game.state.arena.objective(rift_arena::Team::Tide) + ivec3(0, -2, 3))
                    == Block::Button
            }
            Self::Skyway => {
                events
                    .iter()
                    .any(|e| matches!(e.kind, Effect::DiveHit(_)) && e.actor == 0 && e.target == Some(1))
                    && p.pos.distance(vec3(7.5, 9., 0.5)) < 3.25
                    && matches!(game.terrain.get(ivec3(-1, 22, 0)), Block::Stair(_))
                    && game.terrain.get(ivec3(3, 22, 0)) == Block::Tide
            }
            Self::Bridge => {
                p.grounded
                    && p.pos.x >= 17.
                    && (10..=16).all(|x| (-3..=3).any(|z| game.terrain.get(ivec3(x, 8, z)) == Block::Tide))
            }
            Self::Drop => events.iter().any(|e| e.kind == Effect::Save && e.actor == 0) && p.pos.y < 11.,
            Self::Cannon => {
                let target = game.state.cannons[1].cell + ivec3(12, 1, 0);
                game.terrain.get(target) == Block::Air
                    && events
                        .iter()
                        .any(|e| e.kind == Effect::Blast && (e.pos.x - target.x as f32).abs() < 3.)
            }
            Self::Rig => {
                events.iter().any(|e| e.kind == Effect::Foam)
                    && game.state.shots.iter().any(|s| s.kind == rift_arena::ShotKind::Tnt && s.vel.x > 18.)
            }
            Self::Defend => game.state.flags[0] == Flag::Home && p.pos.distance(vec3(-27.5, 9., 0.5)) < 1.6,
        }
    }

    pub fn demonstration(self, game: &Game) -> Input {
        use rift_arena::{Recipe, key::*};
        let p = &game.state.players[0];
        let mut cmd = Input { seq: game.state.tick + 1, ..Input::facing(p) };
        let Some(t) = game.state.tick.checked_sub(HZ) else { return cmd };
        let build = FORWARD | SNEAK | ACTION;
        match self {
            Self::Free => {}
            Self::Gear => {
                if t < 110 {
                    cmd.keys = ACTION;
                }
                if t == 140 {
                    cmd.craft = Some(Recipe::Plate);
                }
            }
            Self::Trench => {
                if t < 20 {
                    cmd.keys = ACTION;
                } else if t == 48 {
                    cmd.craft = Some(Recipe::Buttons);
                    cmd.item = Item::Button;
                } else if t == 74 {
                    cmd.keys = ACTION;
                }
            }
            Self::Ladder => {
                if t == 0 {
                    cmd.craft = Some(Recipe::Ladders);
                }
                if (18..45).contains(&t) {
                    cmd.keys = ACTION;
                }
                if t >= 56 {
                    cmd.keys = if (81..97).contains(&t) { SNEAK } else { FORWARD };
                    cmd.look(vec3(1., if p.pos.y < 14. { 0.4 } else { 0. }, 0.));
                }
            }
            Self::Skyway => {
                if t == 0 {
                    cmd.craft = Some(Recipe::Stairs);
                }
                if (18..125).contains(&t) {
                    cmd.keys = build;
                } else if t >= 125 && p.pos.x < 3.65 {
                    cmd.keys = build;
                    cmd.item = Item::Brick;
                } else if game.state.players[1].hp < rift_arena::HP {
                    // A render frame can include more than one simulation tick.
                    // Keep the focus on the opponent after the strike.
                    cmd.look(game.state.players[1].pos + Vec3::Y * 1.24 - p.eye());
                } else if p.dive > 0 {
                    cmd.item = Item::Blade;
                    cmd.look(game.state.players[1].pos + Vec3::Y * 1.52 - p.eye());
                    cmd.pitch = cmd.pitch.min(p.pitch + 0.16);
                    if p.dive == DIVE_TICKS - 13 {
                        cmd.keys = ACTION;
                    }
                } else if t >= 125 {
                    cmd.item = Item::Bucket;
                    cmd.look(vec3(0.01, -1., 0.));
                    if p.pos.x < 6.7 {
                        cmd.keys |= FORWARD;
                    }
                    if p.pos.y < 12. {
                        cmd.keys |= ACTION;
                    }
                }
            }
            Self::Bridge => cmd.keys = build,
            Self::Drop => {
                if p.pos.y < 12. {
                    cmd.keys = ACTION;
                } else if t < 19 {
                    cmd.keys = FORWARD;
                }
                if t >= 19 {
                    cmd.look(Vec3::NEG_Y);
                }
            }
            Self::Cannon => {
                cmd.look(Vec3::X);
                if t == 40 {
                    cmd.keys = ACTION;
                }
            }
            Self::Rig => {
                if t >= 18 {
                    cmd.item = Item::Tnt;
                }
                cmd.look(if (18..40).contains(&t) { vec3(4., -0.59, 0.) } else { vec3(2., -1.59, 0.) });
                if t > 48 {
                    // Raise the view from the booster to both fuses, then the flight path.
                    let lift = ((t - 48) as f32 / 12.).min(1.);
                    let launch = (t.saturating_sub(74) as f32 / 9.).min(1.);
                    cmd.pitch += (-0.19 - cmd.pitch) * lift + 0.26 * launch;
                }
                if matches!(t, 0 | 32 | 48) {
                    cmd.keys = ACTION;
                }
            }
            Self::Defend => cmd.keys = FORWARD,
        }
        cmd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripted_controls_complete_each_scenario() {
        for arena in Arena::CLASSIC {
            for drill in Drill::ALL.into_iter().skip(1) {
                let mut g = drill.begin(arena);
                let mut done = false;
                for _ in 0..HZ * 10 {
                    assert!(g.input(0, drill.demonstration(&g)));
                    g.step();
                    let events = g.take_events();
                    if drill.complete(&g, &events) {
                        done = true;
                        break;
                    }
                }
                assert!(done, "{arena:?} {drill:?} {:?}", g.state.players[0]);
            }
        }
    }
}
