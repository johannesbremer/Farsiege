use glam::{IVec3, Vec3, ivec3, vec3};
use rift_arena::{
    world::{self, Block, Terrain, center, home},
    *,
};

fn solo() -> Game {
    let mut g = Game::practice();
    g.state.players[0].pos = vec3(0.5, 9., 0.5);
    g
}

fn set(g: &mut Game, id: usize, item: Item, keys: u16, aim: Vec3) {
    let mut cmd = Input { keys, item, seq: g.state.tick, ..Input::default() };
    cmd.look(aim);
    assert!(g.input(id, cmd));
}

fn step(g: &mut Game, count: u32) {
    for _ in 0..count {
        g.step();
    }
}

#[test]
fn continuous_sweep_hits_floor_and_water_save_works_in_last_tick() {
    let mut dry = solo();
    dry.state.players[0].pos.y = 10.;
    dry.state.players[0].vel.y = -39.;
    dry.state.players[0].grounded = false;
    let mut wet = solo();
    wet.state.players[0] = dry.state.players[0].clone();
    dry.step();
    assert_eq!(dry.state.players[0].pos.y, 9.);
    assert!(!dry.state.players[0].alive());
    set(&mut wet, 0, Item::Bucket, key::ACTION, Vec3::NEG_Y);
    wet.step();
    assert_eq!(wet.state.players[0].hp, HP);
    assert!(wet.state.players[0].wet);
    assert!(wet.take_events().iter().any(|e| e.kind == Effect::Save));
    assert_eq!(wet.terrain.get(ivec3(0, 9, 0)), Block::Water);
    step(&mut wet, HZ * 14 + 2);
    assert_eq!(wet.terrain.get(ivec3(0, 9, 0)), Block::Air);
}

#[test]
fn crouching_at_a_broken_bridge_stops_a_fall_and_places_real_floor() {
    let mut g = solo();
    g.state.players[0].pos = vec3(11.5, 9., 0.5);
    for x in 12..=16 {
        for y in 0..=8 {
            g.terrain.set(ivec3(x, y, 0), Block::Air);
        }
    }
    for _ in 0..28 {
        set(&mut g, 0, Item::Brick, key::SNEAK | key::FORWARD, vec3(1., -1., 0.));
        g.step();
    }
    assert!(g.state.players[0].grounded && g.state.players[0].pos.x < 12.31);
    for _ in 0..64 {
        set(&mut g, 0, Item::Brick, key::SNEAK | key::FORWARD | key::ACTION, vec3(1., -1., 0.));
        g.step();
    }
    assert!(g.state.players[0].pos.x > 16.5, "{:?}", g.state.players[0]);
    for x in 12..=16 {
        assert_eq!(g.terrain.get(ivec3(x, 8, 0)), Block::Tide);
    }
}

#[test]
fn raycast_reports_correct_face_on_all_axes_and_never_tunnels() {
    let mut w = Terrain::new();
    let at = ivec3(3, 26, 4);
    w.set(at, Block::Stone);
    for axis in [IVec3::X, IVec3::Y, IVec3::Z, IVec3::NEG_X, IVec3::NEG_Y, IVec3::NEG_Z] {
        let start = center(at + axis * 3);
        let hit = w.trace(start, -axis.as_vec3(), 3., false).unwrap();
        assert_eq!(hit.voxel, at);
        assert_eq!(hit.face, axis);
        assert_eq!(hit.distance, 2.5);
    }
    assert!(w.trace(center(at), Vec3::ZERO, 10., false).is_none());
}

#[test]
fn scoring_while_own_flag_is_held_leaves_it_with_the_enemy_until_void_death() {
    let mut g = Game::new();
    g.join();
    g.join();
    g.state.players[0].pos = home(Team::Flare);
    g.state.players[1].pos = home(Team::Tide);
    g.step();
    assert_eq!(g.state.flags, [Flag::Held(1), Flag::Held(0)]);
    g.state.players[0].pos = home(Team::Tide);
    g.state.players[1].pos = vec3(2.5, 9., 0.5);
    g.step();
    assert_eq!(g.state.scores, [1, 0]);
    assert_eq!(g.state.players[0].captures, 1);
    assert_eq!(g.state.flags, [Flag::Held(1), Flag::Home]);
    g.state.players[1].pos = vec3(9., -6., 10.);
    g.step();
    assert_eq!(g.state.scores, [1, 0]);
    assert_eq!(g.state.flags, [Flag::Home; 2]);
    for _ in 0..2 {
        g.state.players[0].pos = home(Team::Flare);
        g.step();
        g.state.players[0].pos = home(Team::Tide);
        g.step();
    }
    assert_eq!(g.state.winner, Some(Team::Tide));
    assert_eq!(g.state.players[0].captures, 3);
}

#[test]
fn scoring_while_own_flag_is_dropped_leaves_it_in_place() {
    let mut g = Game::new();
    g.join();
    g.join();
    let drop_pos = vec3(0.5, 9., 0.5);
    g.state.flags = vec![Flag::Held(1), Flag::Dropped(drop_pos, 100)];
    g.state.players[1].pos = home(Team::Flare);
    g.step();
    assert_eq!(g.state.scores, [0, 1]);
    assert_eq!(g.state.flags, [Flag::Home, Flag::Dropped(drop_pos, 99)]);
}

#[test]
fn lethal_fall_on_land_returns_flag_immediately() {
    let mut g = Game::new();
    g.join();
    g.join();
    g.state.flags[1] = Flag::Held(0);
    let p = &mut g.state.players[0];
    p.pos = vec3(0.5, 9.5, 0.5);
    p.vel.y = -39.;
    g.step();
    assert!(!g.state.players[0].alive());
    assert_eq!(g.state.flags[1], Flag::Home);
}

#[test]
fn building_items_and_buckets_cannot_strike_or_mine() {
    for item in [Item::Brick, Item::Stair, Item::Ladder, Item::Button, Item::Bucket] {
        let mut g = Game::new();
        g.join();
        g.join();
        g.state.players[0].pos = vec3(0.5, 9., 0.5);
        g.state.players[1].pos = vec3(3.1, 9., 0.5);
        g.state.players[1].immunity = 0;
        set(&mut g, 0, item, key::ACTION, Vec3::X);
        g.step();
        assert_eq!(g.state.players[1].hp, HP);
        assert_eq!(g.state.players[0].cooldown, 0);
        set(&mut g, 0, item, key::ACTION, Vec3::NEG_Y);
        g.step();
        assert_eq!(g.state.players[0].mining, None);
    }
}

#[test]
fn bow_release_and_occlusion_use_swept_hits() {
    for wall in [false, true] {
        let mut g = Game::new();
        g.join();
        g.join();
        g.state.players[0].pos = vec3(0.5, 9., 0.5);
        g.state.players[1].pos = vec3(7.5, 9., 0.5);
        g.state.players[1].immunity = 0;
        if wall {
            g.terrain.set(ivec3(3, 10, 0), Block::Tile);
        }
        for _ in 0..BOW_CHARGE {
            set(&mut g, 0, Item::Bow, key::ACTION, Vec3::X);
            g.step();
        }
        set(&mut g, 0, Item::Bow, 0, Vec3::X);
        step(&mut g, 7);
        assert_eq!(g.state.players[1].hp == HP, wall);
    }
}

#[test]
fn fixed_guns_survive_blasts_and_fire_with_the_operators_ammo() {
    for arena in Arena::ALL {
        let mut game = Game::practice_on(arena);
        assert_eq!(game.state.cannons.len(), if arena == Arena::Breakwater { 60 } else { 4 });
        let at = game.state.cannons[1].cell;
        game.state.shots.push(Shot {
            id: 55,
            owner: 0,
            kind: ShotKind::Tnt,
            pos: center(at + IVec3::Z),
            vel: Vec3::ZERO,
            fuse: 1,
        });
        game.step();
        assert!(game.take_events().iter().any(|e| e.kind == Effect::Blast));
        assert_eq!(game.terrain.get(at), Block::Cannon);
        assert_eq!(game.terrain.get(at - IVec3::Y), Block::Bedrock);
    }
}

#[test]
fn sunvault_guns_can_bomb_the_middle_island_from_both_sides() {
    let arena = Arena::Sunvault;
    for index in 0..2 {
        let mut g = Game::practice_on(arena);
        let gun = &g.state.cannons[index];
        let forward = direction(gun.yaw, 0.);
        assert!(forward.x * (gun.cell.x as f32) < 0.);
        g.state.players[0].pos = center(gun.cell) - forward * 2. - Vec3::Y * 0.5;
        set(&mut g, 0, Item::Tnt, key::ACTION, forward - Vec3::Y * 0.19);
        g.step();
        assert_eq!(g.state.shots[0].kind, ShotKind::Shell);
        assert_eq!(g.state.players[0].tnt, MAX_TNT - 1);
        step(&mut g, 120);
        assert!(g.take_events().iter().any(|e| e.kind == Effect::Blast && e.pos.x.abs() < 8.));
        assert!(g.terrain.patch().iter().any(|edit| edit.1 == Block::Air && edit.0.x.abs() < 8));
    }
}

#[test]
fn forward_cannons_can_fire_under_adjacent_stair_bridges() {
    for arena in [Arena::Sunvault, Arena::Breakwater, Arena::Crags, Arena::Fjord] {
        for side in [-1, 1] {
            let mut g = Game::practice_on(arena);
            let gun = g.state.cannons.iter().find(|c| c.cell.z.signum() == side).unwrap().cell;
            let forward = IVec3::X * side;
            let lane = gun - IVec3::Z * side;
            let edge = if arena == Arena::Breakwater {
                -10
            } else if arena.front() == 0 {
                -19
            } else {
                -arena.front()
            };
            assert_eq!(gun.x * side, edge + 1);
            for depth in 1..=3 {
                let path = gun - forward * depth;
                assert!(g.terrain.get(path - IVec3::Y).solid());
                assert_eq!(g.terrain.get(path), Block::Air);
                assert_eq!(g.terrain.get(path + IVec3::Y), Block::Air);
            }
            let operator = gun - forward * 2;
            g.state.players[0].pos = center(operator) - Vec3::Y * 0.5;
            for step in 1..=8 {
                let at = lane + forward * step + IVec3::Y * (step - 1);
                g.terrain.set(at, Block::Stair(world::Facing::from_dir(forward.as_vec3())));
            }
            // Cross into the adjacent lane after the stairs have risen above the muzzle.
            set(&mut g, 0, Item::Tnt, key::ACTION, vec3(8. * side as f32, -1.5, -side as f32));
            step(&mut g, 9);
            let shell = &g.state.shots[0];
            assert_eq!(shell.kind, ShotKind::Shell);
            assert!((shell.pos.x - center(gun).x) * side as f32 > 8., "{arena:?}");
            assert_eq!(world::cell(shell.pos).z, lane.z);
            assert!(shell.pos.y < (gun.y + 2) as f32);
        }
    }
}

#[test]
fn forward_towers_keep_a_clear_shot_under_friendly_stairs_to_the_opposing_ramp() {
    // Reproduce two bot-built approaches from the Flare side at 30 seconds.
    for (arena, target, yaw, pitch) in
        [(Arena::Crags, ivec3(-18, 10, 4), 0.428, 0.177), (Arena::Fjord, ivec3(-22, 12, 10), 0.466, 0.348)]
    {
        let mut g = Game::practice_on(arena);
        let gun = g.state.cannons[0].cell;
        g.state.players[0].pos = center(gun) + vec3(2., -0.5, 0.);
        for rise in 1..=7 {
            g.terrain.set(ivec3(arena.front() - rise, 8 + rise, -10), Block::Stair(world::Facing::West));
        }
        g.terrain.set(target, Block::Stair(world::Facing::East));
        let eye = g.state.players[0].eye();
        let sight = g.terrain.trace(eye, (center(target) - eye).normalize(), 70., false).unwrap();
        assert_eq!(sight.voxel, target);
        set(&mut g, 0, Item::Tnt, key::ACTION, direction(std::f32::consts::PI - yaw, pitch));
        step(&mut g, 3 * HZ);
        let events = g.take_events();
        assert!(
            events.iter().any(|e| e.kind == Effect::Blast && e.pos.distance(center(target)) < 1.),
            "{arena:?} {events:?}"
        );
        assert_eq!(g.terrain.get(target), Block::Air);
    }
}

#[test]
fn underwater_charge_launches_tnt_without_destroying_the_barrel() {
    let mut g = solo();
    let at = ivec3(3, 9, 0);
    g.terrain.set(at, Block::Water);
    let below = g.terrain.get(at - IVec3::Y);
    for (id, x, fuse) in [(0, 0., 1), (1, 1., 60)] {
        g.state.shots.push(Shot {
            id,
            owner: 0,
            kind: ShotKind::Tnt,
            pos: center(at) + Vec3::X * x,
            vel: Vec3::ZERO,
            fuse,
        });
    }
    g.step();
    assert_eq!(g.terrain.get(at - IVec3::Y), below);
    assert!(g.state.shots[0].vel.x > 20.);
    assert!(g.state.shots[0].vel.y > 8.);
    assert!(g.take_events().iter().any(|e| e.kind == Effect::Foam));
}

#[test]
fn corrupt_stale_and_unowned_inputs_do_not_move_a_player() {
    let mut g = solo();
    assert!(!g.input(12, Input::default()));
    assert!(!g.input(0, Input { pitch: f32::NAN, ..Input::default() }));
    assert!(!g.input(0, Input { keys: u16::MAX, ..Input::default() }));
    assert!(g.input(0, Input { seq: 2, ..Input::default() }));
    assert!(!g.input(0, Input { seq: 1, keys: key::JUMP, ..Input::default() }));
    g.step();
    assert_eq!(g.state.players[0].ack, 2);
    assert_eq!(g.state.players[0].pos.y, 9.);
}

#[test]
fn incremental_and_late_join_worlds_agree() {
    let mut g = solo();
    let mut replica = Terrain::new();
    let point = ivec3(6, 15, 0);
    g.terrain.set(point, Block::Tide);
    for b in [Block::Stone, Block::Air, Block::Flare] {
        g.terrain.set(point, b);
        let bytes = serde_json::to_vec(&g.frame()).unwrap();
        let delta: Frame = serde_json::from_slice(&bytes).unwrap();
        for edit in delta.edits {
            replica.apply(edit);
        }
        assert!(g.frame().edits.is_empty());
    }
    assert_eq!(replica.get(point), g.terrain.get(point));
    assert_eq!(g.welcome(0).edits, vec![world::Edit(point, Block::Flare, None)]);
}

// A legal timeout in one opening doesn't mean bots can't finish the objective.
// Rematches vary the bots' routes. Check every result and require an outright
// objective win within the series for each map.
fn check_bot_series(arena: Arena) {
    let mut game = Game::on_map(arena);
    let mut results = Vec::new();
    let target = FLAG_LIMIT;
    for _ in 0..3 {
        if arena == Arena::Breakwater {
            for x in -3..=3 {
                assert_eq!(game.terrain.get(ivec3(x, 8, 0)), Block::Air);
            }
        }
        let mut built = false;
        let mut bridge = [false; 2];
        for _ in 0..ROUND_TICKS {
            game.step();
            built |= game.take_events().iter().any(|e| e.kind == Effect::Place);
            for world::Edit(p, b, _) in game.terrain.take_edits() {
                if p.y == 8
                    && p.x.abs() <= 3
                    && p.z.abs() <= 16
                    && let Some(t) = b.team()
                {
                    bridge[t as usize] = true;
                }
            }
            if game.state.ended.is_some() {
                break;
            }
        }
        let s = &game.state;
        let context = format!("{arena:?} round {} at tick {}: {:?}", s.round, s.tick, s.scores);
        assert!(built, "{context}");
        if arena == Arena::Breakwater {
            assert_eq!(bridge, [true, true], "{context}");
        }
        assert_eq!(s.ended, Some(s.tick), "{context}");
        let [tide, flare] = s.scores;
        let winner = if tide > flare {
            Some(Team::Tide)
        } else if flare > tide {
            Some(Team::Flare)
        } else {
            None
        };
        assert_eq!(s.winner, winner, "{context}");
        assert!(s.tick == ROUND_TICKS || s.scores.contains(&target), "{context}");
        results.push((s.tick, s.scores));
        game.restart();
        assert_eq!(game.state.arena, arena);
        assert!(game.terrain.patch().is_empty());
    }
    assert!(
        results
            .iter()
            .any(|(tick, scores)| *tick < ROUND_TICKS && scores.contains(&target) && scores[0] != scores[1]),
        "No objective win for {arena:?}: {results:?}"
    );
}

#[test]
fn bots_build_and_play_to_an_objective_win() {
    check_bot_series(Arena::Sunvault);
}

#[test]
fn players_can_build_a_water_cannon_from_two_ordinary_charges() {
    // At the middle of the deck looking east, put a source two blocks ahead.
    // The dry projectile goes four blocks ahead. Prime the wet charge last.
    let mut g = solo();
    g.terrain.set(ivec3(4, 9, 0), Block::Flare);
    let mut prime = |tick: u32, item: Item, x: f32| {
        assert_eq!(g.state.tick, tick);
        set(&mut g, 0, item, key::ACTION, vec3(x, if x > 3. { -0.59 } else { -1.59 }, 0.));
        g.step();
        set(&mut g, 0, item, 0, Vec3::X);
        step(&mut g, 8);
    };
    prime(0, Item::Bucket, 2.);
    prime(9, Item::Tnt, 4.);
    prime(18, Item::Tnt, 2.);
    assert_eq!(g.state.shots.len(), 2);
    assert_eq!(g.state.players[0].tnt, 4);
    let floor = g.terrain.get(ivec3(2, 8, 0));
    assert!(g.state.shots.iter().all(|s| s.kind == ShotKind::Tnt));
    assert_eq!(g.state.shots[0].fuse, 57);
    assert_eq!(g.state.shots[1].fuse, 27);
    step(&mut g, 30);
    assert_eq!(g.state.shots.len(), 1);
    let projectile = &g.state.shots[0];
    assert!(projectile.vel.x > 20. && projectile.pos.y > 9.6);
    step(&mut g, 38);
    assert_eq!(g.terrain.get(ivec3(2, 8, 0)), floor);
    assert!(g.take_events().iter().any(|e| e.kind == Effect::Blast && e.pos.x > 19.));
}

#[test]
fn sprinting_knocks_harder_and_a_falling_hit_is_critical() {
    let strike = |speed: f32, fall: f32| {
        let mut g = Game::new();
        g.join();
        g.join();
        g.state.players[0].pos = vec3(0.5, 9., 0.5);
        g.state.players[0].vel = vec3(speed, fall, 0.);
        g.state.players[1].pos = vec3(3.2, 9., 0.5);
        g.state.players[1].immunity = 0;
        set(&mut g, 0, Item::Blade, key::SPRINT | key::ACTION, Vec3::X);
        g.step();
        let v = &g.state.players[1];
        (v.hp, v.vel.x)
    };
    let normal = strike(0., 0.);
    let sprint = strike(7., 0.);
    let falling = strike(0., -4.);
    assert!(sprint.1 > normal.1);
    assert!(falling.0 < normal.0);
}

#[test]
fn an_unfocused_connection_stops_after_its_input_expires() {
    let mut g = solo();
    set(&mut g, 0, Item::Blade, key::FORWARD, Vec3::X);
    step(&mut g, 27);
    let at = g.state.players[0].pos;
    assert!(at.x > 1.);
    step(&mut g, 20);
    assert_eq!(g.state.players[0].pos, at);
}

#[test]
fn enemy_wall_blocks_melee_and_blade_does_not_destroy_it() {
    let mut g = Game::new();
    g.join();
    g.join();
    g.state.players[0].pos = vec3(0.5, 9., 0.5);
    g.state.players[1].pos = vec3(3.2, 9., 0.5);
    g.state.players[1].immunity = 0;
    let wall = ivec3(2, 10, 0);
    g.terrain.set(wall, Block::Flare);
    set(&mut g, 0, Item::Blade, key::ACTION, Vec3::X);
    g.step();
    assert_eq!(g.state.players[1].hp, HP);
    assert_eq!(g.terrain.get(wall), Block::Flare);
}

#[test]
fn spawn_floor_and_headroom_survive_explosives() {
    let mut g = solo();
    let spawn = world::spawn(0);
    let floor = world::cell(spawn) - IVec3::Y;
    g.state.players[0].pos = spawn;
    set(&mut g, 0, Item::Brick, key::ACTION, vec3(1., -0.8, 0.));
    g.step();
    assert_eq!(g.state.players[0].bricks, MAX_BRICKS);
    g.state.shots.push(Shot {
        id: 20,
        owner: 0,
        kind: ShotKind::Tnt,
        pos: spawn + Vec3::Y * 0.2,
        vel: Vec3::ZERO,
        fuse: 1,
    });
    g.step();
    assert_eq!(g.terrain.get(floor), Block::Basalt);
    // The upward blast first launches the player. A fatal fall starts the respawn timer later.
    step(&mut g, SPAWN_DELAY as u32 + 3 * HZ);
    assert!(g.state.players[0].alive());
    assert_eq!(g.state.players[0].pos.y, spawn.y);
}

#[test]
fn scooping_only_the_source_leaves_no_water_in_the_join_patch() {
    let mut g = solo();
    let at = ivec3(2, 9, 0);
    set(&mut g, 0, Item::Bucket, key::ACTION, vec3(2., -1.59, 0.));
    g.step();
    assert_eq!(g.terrain.get(at), Block::Water);
    assert_eq!(g.frame().edits.len(), 5);
    set(&mut g, 0, Item::Bucket, 0, Vec3::X);
    step(&mut g, 5);
    set(&mut g, 0, Item::Bucket, key::ACTION, vec3(1., -1., 0.));
    g.step();
    assert!(g.state.players[0].refill > 0);
    assert!(g.frame().edits.iter().all(|e| e.1 == Block::Water));
    set(&mut g, 0, Item::Bucket, 0, Vec3::X);
    step(&mut g, 5);
    // Stand directly above the source so the ray reaches it before any of the splash.
    g.state.players[0].pos.x = 2.5;
    let count = g.welcome(0).edits.len();
    assert!(count > 5);
    g.frame();
    set(&mut g, 0, Item::Bucket, key::ACTION, Vec3::NEG_Y);
    g.step();
    assert_eq!(g.state.players[0].refill, 0);
    assert_eq!(g.frame().edits.len(), count);
    assert!(g.welcome(0).edits.is_empty());
}

#[test]
fn only_rerouted_water_is_resent_after_building() {
    let mut g = solo();
    set(&mut g, 0, Item::Bucket, key::ACTION, vec3(2., -1.59, 0.));
    g.step();
    assert_eq!(g.frame().edits.len(), 5);
    set(&mut g, 0, Item::Bucket, 0, Vec3::X);
    step(&mut g, 60);
    g.frame();
    // First build beyond the edge of the pool.
    g.state.players[0].pos.x = -6.5;
    set(&mut g, 0, Item::Brick, key::ACTION, vec3(-2., -1.59, 0.));
    g.step();
    let far = g.frame();
    assert_eq!(far.edits[0].1, Block::Tide);
    assert!(far.edits.iter().all(|e| e.1 != Block::Water));
    set(&mut g, 0, Item::Brick, 0, Vec3::X);
    step(&mut g, 5);
    // Blocking x=-2 forces water reaching x=-3 to take two extra steps.
    g.state.players[0].pos.x = 0.5;
    let behind = ivec3(-3, 9, 0);
    assert_eq!(g.terrain.flow(behind), Some(world::Flow::Stream(5)));
    set(&mut g, 0, Item::Brick, key::ACTION, vec3(-2., -1.59, 0.));
    step(&mut g, 5);
    let frame = g.frame();
    let wet: Vec<_> = frame.edits.iter().copied().filter(|e| e.1 == Block::Water).collect();
    assert_eq!(wet, [world::Edit(behind, Block::Water, Some(world::Flow::Stream(7)))]);
    assert_eq!(frame.edits[0].1, Block::Tide);
    assert_eq!(g.terrain.get(ivec3(2, 9, 0)), Block::Water);
}

#[test]
fn both_teams_can_launch_onto_the_high_route_and_build_to_mid() {
    for s in [-1, 1] {
        let mut g = solo();
        g.state.players[0].pos = vec3(26. * s as f32 + 0.5, 9., 3. * s as f32 + 0.5);
        set(&mut g, 0, Item::Blade, key::JUMP, Vec3::Z);
        g.step();
        assert!(g.take_events().iter().any(|e| e.kind == Effect::Spring));
        for _ in 0..70 {
            let toward = vec3(25. * s as f32 + 0.5, 15., 6. * s as f32 + 0.5) - g.state.players[0].pos;
            let keys = if toward.flat().length() > 0.85 { key::FORWARD } else { 0 };
            set(&mut g, 0, Item::Blade, keys, toward.flat());
            g.step();
            if g.state.players[0].grounded {
                break;
            }
        }
        let p = &g.state.players[0];
        assert!(p.grounded && p.pos.y >= 14., "missed the roof: {p:?}");
        g.state.players[0].pos = vec3(19. * s as f32 + 0.5, 15., 6. * s as f32 + 0.5);
        for _ in 0..157 {
            set(&mut g, 0, Item::Brick, key::SNEAK | key::ACTION | key::FORWARD, vec3(-(s as f32), -1., 0.));
            g.step();
        }
        assert!((g.state.players[0].pos.x - 0.5).abs() < 7.5);
        for x in 8..=18 {
            assert_eq!(g.terrain.get(ivec3(s * x, 14, s * 6)), Block::Tide);
        }
    }
}

#[test]
fn bots_fire_cannons_in_flag_matches_with_a_human_player() {
    for arena in Arena::ALL {
        for skill in [BotSkill::Easy, BotSkill::Normal, BotSkill::Hard] {
            check_gunners(arena, skill, 1);
        }
    }
}

#[test]
fn bots_take_over_when_humans_fill_both_gunner_slots() {
    for arena in Arena::CLASSIC {
        check_gunners(arena, BotSkill::Normal, 4);
    }
}

fn check_gunners(arena: Arena, skill: BotSkill, humans: usize) {
    let mut game = Game::on_map(arena).with_skill(skill);
    for _ in 0..humans {
        game.join().unwrap();
    }
    let mut fired = [false; 2];
    for _ in 0..HZ * 90 {
        game.step();
        for e in game.take_events() {
            if e.kind == Effect::Launch
                && game.state.players[e.actor].bot
                && !game.state.carrying(e.actor)
                && game.state.shots.iter().any(|shot| shot.owner == e.actor && shot.kind == ShotKind::Shell)
            {
                fired[Team::of(e.actor) as usize] = true;
            }
        }
        if fired == [true; 2] {
            return;
        }
    }
    panic!("{arena:?} {skill:?} with {humans} humans: teams fired {fired:?}");
}

#[test]
fn bots_fire_fixed_cannons_with_the_same_ammo_limit() {
    let mut game = Game::new();
    let mut fired = [None; SLOTS];
    let mut repeated = false;
    let mut exhausted = false;
    for _ in 0..HZ * 90 {
        game.step();
        for e in game.take_events() {
            if e.kind != Effect::Launch {
                continue;
            }
            let p = &game.state.players[e.actor];
            assert_eq!(p.item, Item::Tnt);
            assert!(p.tnt < MAX_TNT);
            assert!(game.state.tick >= HZ);
            exhausted |= p.tnt == 0;
            if let Some(tick) = fired[e.actor] {
                let elapsed = game.state.tick - tick;
                assert!(elapsed >= 48);
                repeated |= elapsed <= 2 * HZ;
            }
            fired[e.actor] = Some(game.state.tick);
        }
        if game.state.ended.is_some() {
            break;
        }
    }
    assert!(repeated, "no gunner followed up after reloading");
    assert!(exhausted, "no gunner spent the last TNT");
}

#[test]
fn fjord_channels_spill_over_both_cliffs() {
    let w = Terrain::on_map(Arena::Fjord);
    for side in [-1, 1] {
        let edge = Arena::Fjord.front() * side;
        for bank in [-1, 1] {
            for z in 14..=19 {
                assert_eq!(w.get(ivec3(edge + side, 7, bank * z)), Block::Water);
                for y in 0..=7 {
                    assert_eq!(w.get(ivec3(edge, y, bank * z)), Block::Water);
                }
            }
        }
    }
}

#[test]
fn all_arenas_have_rotationally_equivalent_routes_and_safe_spawns() {
    for arena in Arena::ALL {
        let w = Terrain::on_map(arena);
        for index in 0..arena.flags_per_team() * 2 {
            let at = arena.stand(index);
            assert_eq!(w.get(at - IVec3::Y * 2), Block::Anchor);
            for h in -1..=2 {
                assert_eq!(w.get(at + IVec3::Y * h), Block::Air, "{arena:?} stand {index}");
            }
        }
        for id in 0..arena.slots() {
            let feet = world::cell(arena.spawn(id));
            assert_eq!(w.get(feet - IVec3::Y), Block::Basalt);
            assert_eq!(w.get(feet), Block::Air);
            assert_eq!(w.get(feet + IVec3::Y), Block::Air, "{arena:?} at {feet}");
        }
        // The imported worlds have hand-built details that differ on each
        // bank. Their gameplay fixtures still need rotational parity.
        if arena.imported() {
            for i in arena.flag_indices(Team::Tide) {
                let p = arena.stand(i);
                assert_eq!(arena.stand(i + 1), ivec3(-p.x, p.y, -p.z));
            }
            continue;
        }
        for x in 0..arena.bounds().x {
            for y in 0..arena.bounds().y {
                for z in -arena.bounds().z + 1..arena.bounds().z {
                    let p = ivec3(x, y, z);
                    let q = ivec3(-x, y, -z);
                    // Smaller arenas retain an open gap except for the forward tower.
                    let tower = x == arena.front() - 1 && (-14..=-12).contains(&z) && (2..=9).contains(&y);
                    if x < arena.front() && !tower {
                        assert_eq!(w.get(p), Block::Air, "{arena:?} gap at {p}");
                    }
                    let equivalent = match w.get(p) {
                        Block::Ladder(dir) => Block::Ladder(world::Facing::from_dir(-dir.dir().as_vec3())),
                        Block::Stair(dir) => Block::Stair(world::Facing::from_dir(-dir.dir().as_vec3())),
                        Block::Tide => Block::Flare,
                        Block::Flare => Block::Tide,
                        other => other,
                    };
                    assert_eq!(equivalent, w.get(q), "{arena:?} at {p} and {q}");
                }
            }
        }
    }
}

#[test]
fn bots_cross_breakwater_building_the_missing_span_and_play_to_win() {
    check_bot_series(Arena::Breakwater);
}

#[test]
fn simultaneous_lethal_hits_give_every_opposing_pair_equal_priority() {
    for tide in (0..SLOTS).step_by(2) {
        for flare in (1..SLOTS).step_by(2) {
            let mut wins = [0, 0];
            for tick in 0..2 * SLOTS {
                let mut g = Game::new();
                for _ in 0..SLOTS {
                    g.join();
                }
                g.state.tick = tick as u32;
                for (id, x, aim) in [(tide, 0.5, Vec3::X), (flare, 3., Vec3::NEG_X)] {
                    let p = &mut g.state.players[id];
                    p.pos = vec3(x, 9., 0.5);
                    p.hp = 1;
                    p.immunity = 0;
                    set(&mut g, id, Item::Blade, key::ACTION, aim);
                }
                g.step();
                assert_ne!(g.state.players[tide].alive(), g.state.players[flare].alive());
                wins[usize::from(g.state.players[flare].alive())] += 1;
            }
            assert_eq!(wins, [SLOTS, SLOTS], "seats {tide} and {flare}");
        }
    }
}

#[test]
fn forward_build_crosses_the_open_gap_without_crouching() {
    let mut g = solo();
    g.state.players[0].pos.x = 10.5;
    for x in 12..18 {
        assert_eq!(g.terrain.get(ivec3(x, 8, 0)), Block::Air);
    }
    for _ in 0..55 {
        set(&mut g, 0, Item::Brick, key::FORWARD | key::ACTION | key::SPRINT, Vec3::X);
        g.step();
        assert_eq!(g.state.players[0].pos.y, 9.);
    }
    assert!(g.state.players[0].pos.x > 18.);
    for x in 12..18 {
        assert_eq!(g.terrain.get(ivec3(x, 8, 0)), Block::Tide);
    }
}

#[test]
fn walking_auto_jumps_one_block_but_a_timed_jump_is_faster() {
    let cross = |manual: bool| {
        let mut g = solo();
        for x in 3..=8 {
            g.terrain.set(ivec3(x, 9, 0), Block::Stone);
        }
        let mut landed = false;
        for tick in 0..40 {
            let jump = if manual && tick == 6 { key::JUMP } else { 0 };
            set(&mut g, 0, Item::Blade, key::FORWARD | jump, Vec3::X);
            g.step();
            let p = &g.state.players[0];
            landed |= p.grounded && p.pos.y == 10.;
            if p.pos.x >= 5. {
                assert!(landed);
                return tick;
            }
        }
        panic!("failed to cross the ledge");
    };
    assert!(cross(true) < cross(false));
}

#[test]
fn holding_forward_climbs_consecutive_full_blocks() {
    let mut g = solo();
    for x in 1..=3 {
        for y in 9..9 + x {
            g.terrain.set(ivec3(x, y, 0), Block::Stone);
        }
    }
    for _ in 0..60 {
        set(&mut g, 0, Item::Blade, key::FORWARD, Vec3::X);
        g.step();
        let p = &g.state.players[0];
        if p.grounded && p.pos.y == 12. {
            return;
        }
    }
    panic!("failed to reach the top");
}

#[test]
fn auto_jump_respects_walls_headroom_and_sneaking() {
    for (obstacle, keys) in [
        (Some(ivec3(1, 10, 0)), 0),
        (Some(ivec3(0, 11, 0)), 0),
        (Some(ivec3(1, 11, 0)), 0),
        (None, key::SNEAK),
    ] {
        let mut g = solo();
        g.terrain.set(ivec3(1, 9, 0), Block::Stone);
        if let Some(block) = obstacle {
            g.terrain.set(block, Block::Stone);
        }
        for _ in 0..20 {
            set(&mut g, 0, Item::Blade, key::FORWARD | keys, Vec3::X);
            g.step();
            assert_eq!(g.state.players[0].pos.y, 9.);
        }
    }
}

#[test]
fn mirrored_stairs_reach_the_high_piers_without_jumping() {
    for map in [Arena::Sunvault, Arena::Breakwater] {
        for side in [-1., 1.] {
            for flank in [-1., 1.] {
                let mut g = Game::practice_on(map);
                let (start, dir, height) = if map == Arena::Breakwater {
                    (vec3(side * (23. + flank * 8.) + 0.5, 9., -12. * side + 0.5), -side * Vec3::Z, 15.)
                } else {
                    (vec3(side * 33. + 0.5, 9., flank * 6. + 0.5), -side * Vec3::X, 15.)
                };
                g.state.players[0].pos = start;
                for _ in 0..46 {
                    set(&mut g, 0, Item::Blade, key::FORWARD, dir);
                    g.step();
                }
                let p = &g.state.players[0];
                assert_eq!(p.pos.y, height, "{map:?} {:?}", p.pos);
            }
        }
    }
}

#[test]
fn water_seeks_the_nearest_drop_or_spreads_evenly_on_level_ground() {
    for trench in [false, true] {
        let mut g = solo();
        for x in -9..=9 {
            for z in -9..=9 {
                g.terrain.set(ivec3(x, 8, z), Block::Stone);
                g.terrain.set(ivec3(x, 9, z), Block::Air);
            }
        }
        if trench {
            g.terrain.set(ivec3(2, 8, 0), Block::Air);
            g.terrain.set(ivec3(-3, 8, 0), Block::Air);
        }
        set(&mut g, 0, Item::Bucket, key::ACTION, Vec3::NEG_Y);
        g.step();
        set(&mut g, 0, Item::Blade, 0, Vec3::X);
        step(&mut g, 42);
        let mut replica = Terrain::new();
        let welcome: Frame = serde_json::from_slice(&serde_json::to_vec(&g.welcome(0)).unwrap()).unwrap();
        for edit in welcome.edits {
            replica.apply(edit);
        }
        assert_eq!(replica.flow(IVec3::Y * 9), Some(world::Flow::Source));
        if trench {
            assert_eq!(replica.flow(ivec3(2, 8, 0)), Some(world::Flow::Stream(0)));
            assert_eq!(g.terrain.get(ivec3(2, 8, 0)), Block::Water);
            assert_eq!(g.terrain.get(ivec3(-1, 9, 0)), Block::Air);
        } else {
            for dir in [IVec3::X, IVec3::Z, IVec3::NEG_X, IVec3::NEG_Z] {
                for distance in 1..=7 {
                    assert_eq!(
                        replica.flow(IVec3::Y * 9 + dir * distance),
                        Some(world::Flow::Stream(distance as u8))
                    );
                }
                assert_eq!(g.terrain.get(IVec3::Y * 9 + dir * 7), Block::Water);
                assert_eq!(g.terrain.get(IVec3::Y * 9 + dir * 8), Block::Air);
            }
        }
    }
}

#[test]
fn missed_arrows_stick_for_a_minute_or_until_the_block_is_mined() {
    for mine in [false, true] {
        let mut g = solo();
        let wall = ivec3(2, 10, 0);
        g.terrain.set(wall, Block::Tide);
        g.state.shots.push(Shot {
            id: 0,
            owner: 0,
            kind: ShotKind::Arrow,
            pos: vec3(1.5, 10.5, 0.5),
            vel: Vec3::X * 30.,
            fuse: 90,
        });
        g.step();
        let arrow = &g.state.shots[0];
        assert_eq!(arrow.kind, ShotKind::Embedded);
        assert!(arrow.vel.x > 0.99);
        let hit = arrow.pos;
        if mine {
            g.terrain.set(wall, Block::Air);
        } else {
            step(&mut g, HZ * 60 - 1);
            assert_eq!(g.state.shots[0].pos, hit);
        }
        g.step();
        assert!(g.state.shots.is_empty());
    }
}

#[test]
fn short_drops_are_safe_but_high_bridges_still_reward_a_water_save() {
    for (height, expected) in [(5., 100..=100), (10., 70..=90), (25., 0..=0)] {
        let mut game = solo();
        let p = &mut game.state.players[0];
        p.pos.y += height;
        p.grounded = false;
        for _ in 0..60 {
            game.step();
            let p = &game.state.players[0];
            if p.grounded || !p.alive() {
                break;
            }
        }
        let hp = game.state.players[0].hp;
        assert!(expected.contains(&hp), "height {height} left {hp} HP");
    }
}

#[test]
fn opposing_operators_share_a_reload_and_need_line_of_sight() {
    let mut g = Game::practice_with_players(Arena::Sunvault, 2);
    let at = g.state.cannons[1].cell;
    for id in 0..2 {
        g.state.players[id].pos = center(at) - vec3(3., 0.5, id as f32);
        assert_eq!(g.state.nearby_cannon(id, &g.terrain), Some(1));
        set(&mut g, id, Item::Tnt, key::ACTION, Vec3::X);
    }
    g.step();
    assert_eq!(g.state.shots.iter().filter(|s| s.kind == ShotKind::Shell).count(), 1);
    assert_eq!(g.state.players.iter().map(|p| p.tnt as u32).sum::<u32>(), MAX_TNT as u32 * 2 - 1);
    g.terrain.set(at - IVec3::X + IVec3::Y, Block::Stone);
    assert_eq!(g.state.nearby_cannon(0, &g.terrain), None);
}

#[test]
fn sword_reverses_an_incoming_sprint_even_with_forward_held() {
    let mut g = Game::new();
    g.join();
    g.join();
    g.state.players[0].pos = vec3(0.5, 9., 0.5);
    let target = &mut g.state.players[1];
    target.pos = vec3(3., 9., 0.5);
    target.immunity = 0;
    target.vel = Vec3::NEG_X * 7.65;
    set(&mut g, 0, Item::Blade, key::ACTION, Vec3::X);
    set(&mut g, 1, Item::Blade, key::FORWARD | key::SPRINT, Vec3::NEG_X);
    step(&mut g, 6);
    let p = &g.state.players[1];
    assert!(p.pos.x > 3.6 && p.pos.y > 9.2, "{:?}", p.pos);
}

#[test]
fn arrow_push_scales_with_draw() {
    let shoot = |draw| {
        let mut g = Game::new();
        g.join();
        g.join();
        g.state.players[0].pos = vec3(0.5, 9., 0.5);
        g.state.players[0].draw = draw;
        g.state.players[1].pos = vec3(3., 9., 0.5);
        g.state.players[1].immunity = 0;
        set(&mut g, 0, Item::Bow, 0, Vec3::X);
        set(&mut g, 1, Item::Blade, 0, Vec3::NEG_X);
        step(&mut g, 10);
        let p = &g.state.players[1];
        assert!(p.hp < HP);
        p.pos.x - 3.
    };
    let tap = shoot(1);
    let full = shoot(BOW_CHARGE);
    assert!(tap > 0. && full > tap + 0.5, "{tap}, {full}");
}

#[test]
fn large_maps_have_distinct_crossings_with_buildable_gaps() {
    for (arena, count, landing, gap) in [
        (Arena::Highlands, 2, ivec3(25, 26, 0), ivec3(0, 26, 0)),
        (Arena::Summit, 3, ivec3(91, 7, 81), ivec3(0, 8, 0)),
    ] {
        let w = Terrain::on_map(arena);
        assert_eq!(arena.flags_per_team(), count);
        assert!(w.get(landing).solid());
        assert_eq!(w.get(gap), Block::Air);
        assert!(w.can_build(gap));
    }
}

#[test]
fn imported_maps_leave_the_observer_sites_empty() {
    for (arena, min, max) in [
        (Arena::Highlands, ivec3(-6, 48, -59), ivec3(6, 59, -46)),
        (Arena::Summit, ivec3(-8, 8, 37), ivec3(8, 12, 52)),
    ] {
        let w = Terrain::on_map(arena);
        for x in min.x..=max.x {
            for y in min.y..=max.y {
                for z in min.z..=max.z {
                    assert_eq!(w.get(ivec3(x, y, z)), Block::Air, "{arena:?} at {x},{y},{z}");
                }
            }
        }
    }
}

/// No bridging or springs. The imported hills also have one-block ledges
/// to hop up, while the other maps require properly oriented stairs.
fn walkable_floors(w: &Terrain, spawn: IVec3) -> std::collections::HashSet<IVec3> {
    let mut reached = std::collections::HashSet::from([spawn]);
    let mut queue = vec![spawn];
    while let Some(p) = queue.pop() {
        for d in [IVec3::X, -IVec3::X, IVec3::Z, -IVec3::Z] {
            for dy in [-1, 0, 1] {
                let q = p + d + IVec3::Y * dy;
                if reached.contains(&q)
                    || !w.get(q).solid()
                    || w.get(q + IVec3::Y).solid()
                    || w.get(q + 2 * IVec3::Y).solid()
                {
                    continue;
                }
                if dy != 0 && !w.arena.imported() {
                    let step = if dy > 0 { q } else { p };
                    if !matches!(w.get(step), Block::Stair(f) if f.dir() == d * dy) {
                        continue;
                    }
                }
                reached.insert(q);
                queue.push(q);
            }
        }
    }
    reached
}

#[test]
fn upper_batteries_have_stair_access_and_a_clear_shot() {
    for arena in Arena::ALL.into_iter().filter(|a| !a.imported()) {
        let mut game = Game::practice_on(arena);
        let gun = game.state.cannons[2].cell;
        let floor = gun + 2 * IVec3::X - IVec3::Y;
        let spawn = world::cell(arena.spawn(1)) - IVec3::Y;
        let reachable = walkable_floors(&game.terrain, spawn);
        assert!(reachable.contains(&floor), "{arena:?} cannot reach {floor} from {spawn}");
        let landmark = match arena {
            Arena::Sunvault => ivec3(39, 18, 8),
            Arena::Breakwater => ivec3(23, 14, -21),
            Arena::Crags => ivec3(64, 19, 0),
            Arena::Fjord => ivec3(71, 31, -23),
            Arena::Caldera => ivec3(91, 21, 0),
            Arena::Spires => ivec3(89, 23, 0),
            _ => unreachable!(),
        };
        assert!(reachable.contains(&landmark), "{arena:?} cannot reach {landmark} from {spawn}");
        game.state.players[0].pos = center(floor) + 0.5 * Vec3::Y;
        set(&mut game, 0, Item::Tnt, key::ACTION, -Vec3::X);
        game.step();
        assert!(game.state.cannons[2].reload > 0, "{arena:?}");
        step(&mut game, 8);
        assert!(
            game.state
                .shots
                .iter()
                .any(|shot| shot.kind == ShotKind::Shell && shot.pos.x < gun.x as f32 - 5.),
            "{arena:?}"
        );
    }
}

#[test]
fn breakwater_sea_kills_but_bucket_water_on_deck_is_safe() {
    let mut game = Game::practice_on(Arena::Breakwater);
    let at = world::cell(game.state.players[0].pos);
    game.terrain.set(at, Block::Water);
    game.step();
    assert!(game.state.players[0].alive());
    game.state.players[0].pos = vec3(0., SEA_LEVEL + 0.2, 0.);
    game.state.players[0].vel = -Vec3::Y * 9.;
    game.step();
    assert!(!game.state.players[0].alive());
    step(&mut game, SPAWN_DELAY as u32);
    assert!(game.state.players[0].alive());
    assert_eq!(game.state.players[0].pos, Arena::Breakwater.spawn(0));
}

#[test]
fn both_ship_decks_have_reachable_working_broadsides() {
    let mut g = Game::practice_on(Arena::Breakwater);
    let w = &g.terrain;
    let decks = walkable_floors(w, world::cell(g.state.players[0].pos) - IVec3::Y);
    for i in 0..g.state.cannons.len() {
        let c = &g.state.cannons[i];
        let aim = direction(c.yaw, 0.);
        let operator = c.cell - 2 * IVec3::X * (aim.x as i32);
        if c.cell.x < 0 {
            assert!(decks.contains(&(operator - IVec3::Y)), "gun {i} at {:?}", c.cell);
        }
        let gun = c.cell;
        g.state.players[0].pos = center(operator) - Vec3::Y * 0.5;
        g.state.players[0].tnt = MAX_TNT;
        set(&mut g, 0, Item::Tnt, key::ACTION, aim - Vec3::Y * 0.19);
        g.step();
        assert!(g.state.cannons[i].reload > 0, "gun {i} at {gun}");
        step(&mut g, 4);
        assert!(
            g.state
                .shots
                .iter()
                .any(|shot| shot.kind == ShotKind::Shell && (shot.pos - center(gun)).dot(aim) > 4.),
            "blocked port {gun}"
        );
        g.state.shots.clear();
    }
}

#[test]
fn overlapping_batteries_can_damage_the_opposite_hull() {
    for index in 0..2 {
        let mut game = Game::practice_on(Arena::Breakwater);
        let c = &game.state.cannons[index];
        let sign = c.cell.x.signum();
        let ahead = direction(c.yaw, 0.);
        game.state.players[0].pos = center(c.cell) - ahead * 2. - 0.5 * Vec3::Y;
        set(&mut game, 0, Item::Tnt, key::ACTION, ahead + vec3(0., -0.18, 0.07));
        step(&mut game, 30);
        assert!(game.terrain.patch().iter().any(|e| e.0.x.signum() == -sign && e.1 == Block::Air));
    }
}

#[test]
fn elevated_batteries_can_be_crewed_and_fired() {
    for arena in Arena::ALL.into_iter().filter(|&a| a != Arena::Breakwater) {
        let mut game = Game::practice_on(arena);
        for id in 0..2 {
            let side = Team::of(id).sign();
            // The imported arenas have separate front islands. Start at the
            // bridge landing there, and at spawn on the connected maps.
            let start = match arena {
                Arena::Highlands => ivec3(25 * side, 26, 0),
                Arena::Summit => ivec3(30 * side, 9, 10 * side),
                _ => world::cell(arena.spawn(id)) - IVec3::Y,
            };
            assert!(game.terrain.get(start).solid(), "{arena:?} {start}");
            let reachable = walkable_floors(&game.terrain, start);
            for i in 0..game.state.cannons.len() {
                let gun = game.state.cannons[i].cell;
                if gun.x.signum() != side || gun.y == world::DECK + 1 {
                    continue;
                }
                let floor = gun + 2 * side * IVec3::X - IVec3::Y;
                assert!(reachable.contains(&floor), "{arena:?} cannot reach {floor} from {start}");
                // Keep the crew lane and the space above the breech clear.
                for depth in 0..=3 {
                    for h in 1..=3 {
                        let p = gun + ivec3(side * depth, h, 0);
                        assert_eq!(game.terrain.get(p), Block::Air, "{arena:?} obstruction at {p}");
                    }
                }
                game.state.players[0].pos = center(floor) + 0.5 * Vec3::Y;
                game.state.players[0].tnt = MAX_TNT;
                let aim = -Vec3::X * side as f32;
                set(&mut game, 0, Item::Tnt, key::ACTION, aim);
                game.step();
                assert!(game.state.cannons[i].reload > 0, "{arena:?} {gun}");
                step(&mut game, 8);
                assert!(
                    game.state
                        .shots
                        .iter()
                        .any(|shot| shot.kind == ShotKind::Shell && (shot.pos - center(gun)).dot(aim) > 5.),
                    "{arena:?} blocked {gun}"
                );
                game.state.shots.clear();
            }
        }
    }
}
