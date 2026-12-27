//! Interactive, resettable training setups. Every drill uses normal game rules and controls.
use bevy::prelude::*;
use rift_arena::{
    Arena, DIVE_TICKS, Effect, Event, Flag, Game, HZ, Input, Item, Mode, Team,
    world::{Block, center, vents},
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
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
    pub fn name(self, mode: Mode) -> &'static str {
        match self {
            Self::Free => "Free play",
            Self::Bridge => "Bridge",
            Self::Drop => "Water save",
            Self::Cannon => "Cannon",
            Self::Rig => "TNT rig",
            Self::Gear => "Iron gear",
            Self::Ladder => "Ladder",
            Self::Skyway => "Sky dive",
            Self::Trench => "Buttons",
            Self::Defend if mode == Mode::Core => "Repair",
            Self::Defend => "Recover",
        }
    }

    pub fn begin(self, mode: Mode, arena: Arena) -> Game {
        let mut game = if self == Self::Skyway {
            let mut duel = Game::practice_with_players(mode, arena, 2);
            duel.state.players[1].pos = vec3(9.5, 9., 0.5);
            duel
        } else {
            Game::practice_on(mode, arena)
        };
        let p = &mut game.state.players[0];
        let mut aim = Input::default();
        match self {
            Self::Free => return game,
            Self::Gear => {
                p.pos.z = -4.5;
                p.item = Item::Axe;
                aim.look(center(ivec3(-35, 9, -5)) - p.eye());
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
                p.pos = vec3(-30.5, 9., 4.5);
                p.item = Item::Axe;
                aim.look(center(ivec3(-31, 8, 3)) - p.eye());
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
                p.pos = vec3(0.5, 9., 0.5);
                p.item = Item::Cannon;
                game.terrain.set(ivec3(3, 8, 0), Block::Tide);
                for y in 9..=12 {
                    for z in -2..=2 {
                        let b = if y == 10 && z == 0 { Block::Lamp } else { Block::Flare };
                        game.terrain.set(ivec3(20, y, z), b);
                    }
                }
                aim.look(vec3(3., -1.6, 0.));
            }
            Self::Rig => {
                p.pos = vec3(0.5, 9., 0.5);
                p.item = Item::Bucket;
                game.terrain.set(ivec3(2, 8, 0), Block::Tide);
                game.terrain.set(ivec3(4, 9, 0), Block::Flare);
                aim.look(vec3(2., -1.59, 0.));
            }
            Self::Defend if mode == Mode::Core => {
                let v = vents(Team::Tide)[0];
                game.terrain.set(v, Block::Air);
                p.pos = vec3(-26.5, 9., 0.5);
                p.item = Item::Brick;
                aim.look(center(v) - p.eye());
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
            Self::Trench => game.terrain.get(ivec3(-31, 8, 3)) == Block::Button,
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
                game.terrain.get(ivec3(20, 10, 0)) == Block::Air
                    && events.iter().any(|e| e.kind == Effect::Blast && (e.pos.x - 20.).abs() < 3.)
            }
            Self::Rig => {
                events.iter().any(|e| e.kind == Effect::Foam)
                    && game.state.shots.iter().any(|s| s.kind == rift_arena::ShotKind::Tnt && s.vel.x > 18.)
            }
            Self::Defend if game.state.mode == Mode::Core => {
                game.terrain.get(vents(Team::Tide)[0]) == Block::Tide
            }
            Self::Defend => game.state.flags[0] == Flag::Home && p.pos.distance(vec3(-27.5, 9., 0.5)) < 1.6,
        }
    }

    pub fn prompt(self, game: &Game, touch: bool) -> &'static str {
        let hint = |pc, mobile| if touch { mobile } else { pc };
        let p = &game.state.players[0];
        let stack = &p.pack;
        match self {
            Self::Gear if stack.iron == 0 => hint(
                "Hold left on the silver block. It gives you three iron.",
                "Hold Mine on the silver block. It gives you three iron.",
            ),
            Self::Gear if stack.iron < 6 => hint(
                "E then 2 for a blade, 3 for an axe, or mine again for armor.",
                "Craft a blade or axe, or mine again for armor.",
            ),
            Self::Gear => hint(
                "E then 1 to equip iron armor. It lasts until you die.",
                "Tap Craft and choose iron armor. It lasts until you die.",
            ),
            Self::Ladder if stack.ladders == 0 && game.terrain.get(ivec3(2, 9, 0)) == Block::Air => {
                hint("Press E, then 4 to craft eight ladders.", "Tap Craft and choose ladders to make eight.")
            }
            Self::Ladder if !matches!(game.terrain.get(ivec3(2, 14, 0)), Block::Ladder(_)) => hint(
                "Hold right click on the lowest blue block to extend the ladder.",
                "Hold Build on the lowest blue block to extend the ladder.",
            ),
            Self::Ladder => hint(
                "Hold W to climb onto the roof. Shift lets you hang on.",
                "Move forward to climb. Tap Crouch to hang on.",
            ),
            Self::Skyway if stack.stairs == 0 && game.terrain.get(ivec3(-8, 15, 0)) == Block::Air => hint(
                "E then 5 to make stairs. Build above the gold landing pad.",
                "Craft stairs. Build above the gold landing pad.",
            ),
            Self::Skyway if p.pos.y < 22.95 && !game.terrain.get(ivec3(-1, 22, 0)).solid() => hint(
                "Aim down. Hold Shift, W and right click to build eight steps.",
                "Crouch and aim down. Build while moving forward.",
            ),
            Self::Skyway if game.terrain.get(ivec3(3, 22, 0)) != Block::Tide => hint(
                "4  /  Stay crouched. Keep building straight ahead to the pad.",
                "Switch to bricks. Stay crouched and build to the pad.",
            ),
            Self::Skyway if p.dive > 0 => hint(
                "1  /  Look at the guard and left click before the bar runs out!",
                "Select the blade. Aim at the guard and tap Attack!",
            ),
            Self::Skyway if p.pos.y < 11. && p.grounded => hint(
                "Missed the dive hit. Press R to retry or H to see the timing.",
                "Missed the dive hit. Tap Reset or watch the Demo.",
            ),
            Self::Skyway => hint(
                "5  /  Pour on landing. Switch to 1 and strike the guard!",
                "Tap Water as you land. Switch to the blade and strike!",
            ),
            Self::Trench if game.terrain.get(ivec3(-31, 8, 3)).solid() => hint(
                "Hold left to mine the floor tile and expose the dark bedrock.",
                "Hold Mine on the floor tile to expose dark bedrock.",
            ),
            Self::Trench if stack.buttons == 0 => hint(
                "E then 6 to turn two bricks into eight buttons.",
                "Tap Craft to turn two bricks into eight buttons.",
            ),
            Self::Trench => hint(
                "Right click the bedrock. A button denies this building spot.",
                "Build on the bedrock. A button denies this spot.",
            ),
            Self::Free => "Explore the arena and try out your kit.",
            Self::Bridge => hint(
                "Face the gap. Hold W and right click to bridge forward.",
                "Move forward and hold Build to bridge the gap.",
            ),
            Self::Drop => "Walk off the edge. Look straight down and pour just before landing.",
            Self::Cannon if game.state.cannons.is_empty() => hint(
                "Right click the blue tile ahead to set up a cannon.",
                "Aim at the blue tile and tap Deploy to set up a cannon.",
            ),
            Self::Cannon => hint(
                "Aim the dotted arc at the gold target. Left click to fire.",
                "Aim the dotted arc at the gold target. Tap Fire.",
            ),
            Self::Rig if game.terrain.get(ivec3(2, 9, 0)) != Block::Water => {
                "5  /  Pour water on the blue tile, two blocks ahead."
            }
            Self::Rig if game.state.shots.is_empty() => "6  /  Place TNT on top of the raised orange block.",
            Self::Rig if game.state.shots.len() == 1 => hint(
                "6  /  Right click the flooded blue tile to place the booster.",
                "Tap Place on the flooded blue tile for the booster.",
            ),
            Self::Rig if game.state.shots.iter().any(|s| s.kind == rift_arena::ShotKind::Charge) => hint(
                "6  /  Aim at the booster and left click to ignite the pair.",
                "Aim at the booster and tap Ignite to light the pair.",
            ),
            Self::Rig => "Watch the short fuse in the water launch the dry charge.",
            Self::Defend if game.state.mode == Mode::Core => hint(
                "Point at the hole in your reactor. Right click to seal the leak.",
                "Aim into the hole in your reactor. Tap Build to seal the leak.",
            ),
            Self::Defend if game.state.flags[0] == Flag::Home => hint(
                "The flag timed out. Press R to try again.",
                "The flag timed out. Tap Reset to try again.",
            ),
            Self::Defend => "Touch your dropped flag before it returns on its own.",
        }
    }

    /// A watchable solution using the same fixed-step commands as the player.
    /// No inventory, position or block changes are scripted after the drill begins.
    pub fn demonstration(self, game: &Game) -> Input {
        use rift_arena::{Recipe, key::*};
        let p = &game.state.players[0];
        let mut cmd = Input { seq: game.state.tick + 1, ..Input::facing(p) };
        let Some(t) = game.state.tick.checked_sub(HZ) else { return cmd };
        let build = FORWARD | SNEAK | USE;
        match self {
            Self::Free => {}
            Self::Gear => {
                if t < 110 {
                    cmd.keys = ATTACK;
                }
                if t == 140 {
                    cmd.craft = Some(Recipe::Plate);
                }
            }
            Self::Trench => {
                if t < 20 {
                    cmd.keys = ATTACK;
                } else if t == 48 {
                    cmd.craft = Some(Recipe::Buttons);
                    cmd.item = Item::Button;
                } else if t == 74 {
                    cmd.keys = USE;
                }
            }
            Self::Ladder => {
                if t == 0 {
                    cmd.craft = Some(Recipe::Ladders);
                }
                if (18..45).contains(&t) {
                    cmd.keys = USE;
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
                        cmd.keys = ATTACK;
                    }
                } else if t >= 125 {
                    cmd.item = Item::Bucket;
                    cmd.look(vec3(0.01, -1., 0.));
                    if p.pos.x < 6.7 {
                        cmd.keys |= FORWARD;
                    }
                    if p.pos.y < 12. {
                        cmd.keys |= USE;
                    }
                }
            }
            Self::Bridge => cmd.keys = build,
            Self::Drop => {
                if p.pos.y < 12. {
                    cmd.keys = USE;
                } else if t < 19 {
                    cmd.keys = FORWARD;
                }
                if t >= 19 {
                    cmd.look(Vec3::NEG_Y);
                }
            }
            Self::Cannon => {
                if t == 0 {
                    cmd.keys = USE;
                }
                if t > 12 {
                    cmd.look(Vec3::X);
                }
                if t == 40 {
                    cmd.keys = ATTACK;
                }
            }
            Self::Rig => {
                if t >= 18 {
                    cmd.item = Item::Tnt;
                }
                cmd.look(if (18..40).contains(&t) { vec3(4., -0.59, 0.) } else { vec3(2., -1.59, 0.) });
                if t == 62 {
                    cmd.keys = ATTACK;
                } else if t > 62 {
                    // Raise the view from the booster to both fuses, then the flight path.
                    let lift = ((t - 62) as f32 / 12.).min(1.);
                    let launch = (t.saturating_sub(88) as f32 / 9.).min(1.);
                    cmd.pitch += (-0.19 - cmd.pitch) * lift + 0.26 * launch;
                }
                if matches!(t, 0 | 32 | 48) {
                    cmd.keys = USE;
                }
            }
            Self::Defend if game.state.mode == Mode::Core => cmd.keys = USE,
            Self::Defend => cmd.keys = FORWARD,
        }
        cmd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tutorial_drills_are_solvable_with_real_input() {
        for arena in Arena::ALL {
            for mode in [Mode::Core, Mode::Flag] {
                for drill in Drill::ALL.into_iter().skip(1) {
                    let mut g = drill.begin(mode, arena);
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
                    assert!(done, "{arena:?} {mode:?} {drill:?} {:?}", g.state.players[0]);
                }
            }
        }
    }
}
