use glam::{Vec3, vec3};
use rift_arena::{
    world::{Block, center},
    *,
};

#[test]
fn rear_approach_leaves_a_window_to_attack_on_every_difficulty() {
    for skill in [BotSkill::Easy, BotSkill::Normal, BotSkill::Hard] {
        let mut g = Game::new(Mode::Flag).with_skill(skill);
        g.join();
        g.state.players.truncate(2);
        let pos = vec3(0.5, 9., 0.5);
        g.state.players[0].pos = pos - Vec3::X * 2.7;
        g.state.players[0].immunity = 0;
        g.state.players[1].pos = pos;
        g.state.players[1].yaw = 0.;
        g.input(0, Input { item: Item::Brick, seq: 1, ..Default::default() });
        g.step();
        assert_eq!(g.state.players[0].hp, HP);
        assert!(g.state.players[1].yaw.abs() <= 0.46);
        assert!(!g.state.players[1].guarding);
        for _ in 0..30 {
            g.step();
        }
        assert!(g.state.players[0].hp < HP);
    }
}

#[test]
fn runner_clears_a_visible_fuse_before_it_explodes() {
    for map in Arena::CLASSIC {
        let mut g = Game::on_map(Mode::Flag, map);
        g.join();
        g.state.players.truncate(2);
        g.state.players[0].pos = vec3(20.5, 9., 0.5);
        g.state.players[1].pos = vec3(43.5, 9., 0.5);
        g.state.players[1].immunity = 0;
        g.input(0, Input { item: Item::Tnt, seq: 1, pitch: -0.38, keys: key::USE, ..Default::default() });
        for _ in 0..75 {
            g.step();
        }
        assert!(g.take_events().iter().any(|e| e.kind == Effect::Blast));
        assert_eq!(g.state.players[1].hp, HP);
    }
}

#[test]
fn late_roster_sentries_can_patch_as_promptly_as_the_first() {
    for id in [6, 118] {
        let map = Arena::Summit;
        let mut g = Game::on_map(Mode::Core, map);
        let vent = map.vents(Team::Tide)[0];
        g.terrain.set(vent, Block::Air);
        g.state.holes[0] = 1;
        for p in &mut g.state.players {
            if p.id == id {
                p.pos = map.home(Team::Tide) + Vec3::X * 3.;
            } else {
                p.vacant = true;
                p.hp = 0;
                p.bot = false;
            }
        }
        for _ in 0..16 {
            g.step();
        }
        assert!(g.terrain.get(vent).solid());
        assert_eq!(g.state.players[id].repairs, 1);
        assert!((10..=14).contains(&(CORE_CAPACITY - g.state.scores[0])));
    }
}

#[test]
fn sentry_pours_outside_the_front_seal_against_an_incoming_shell() {
    let mut g = Game::new(Mode::Core);
    let home = g.state.arena.home(Team::Flare);
    g.state.players[7].pos = home + vec3(-4., 0., 2.);
    g.state.shots.push(Shot {
        id: 1,
        owner: 0,
        kind: ShotKind::Shell,
        pos: vec3(18., 12., 0.5),
        vel: Vec3::X * 30.,
        fuse: 50,
    });
    g.step();
    let outside = g.state.arena.vents(Team::Flare)[1] - glam::IVec3::X;
    assert!(
        g.take_events().iter().any(|e| e.actor == 7 && e.kind == Effect::Pour && e.pos == center(outside))
    );
}

#[test]
fn orders_are_one_shot_team_scoped_and_expire() {
    let mut g = Game::new(Mode::Core);
    g.join();
    let order = Input { seq: 1, order: Some(TeamOrder::Escort), ..Default::default() };
    g.state.countdown = 1;
    g.input(0, order);
    g.step();
    g.step();
    assert!(g.state.players.iter().all(|p| p.assignment.is_none()));
    let order = Input { seq: 2, ..order };
    g.input(0, order);
    g.input(0, Input { seq: 3, ..Default::default() });
    g.step();
    let responders: Vec<_> = g.state.players.iter().filter(|p| p.assignment.is_some()).collect();
    assert_eq!(responders.len(), 1);
    let bot = responders[0];
    assert!(bot.bot && bot.team() == Team::Tide);
    let until = g.state.tick + 12 * HZ;
    assert_eq!(bot.assignment, Some((TeamOrder::Escort, 0, until)));
    g.state.tick = until - 1;
    g.step();
    assert!(g.state.players.iter().all(|p| p.assignment.is_none()));
    g.input(0, Input { seq: 4, ..order });
    g.step();
    g.leave(0);
    assert!(g.state.players.iter().all(|p| p.assignment.is_none()));
}

#[test]
fn a_knockout_keeps_the_weapon_and_the_final_cause_until_respawn() {
    let mut g = Game::practice_with_players(Mode::Flag, Arena::Sunvault, 2);
    g.state.players[0].pos = vec3(0.5, 9., 0.5);
    g.state.players[1].pos = vec3(3., 9., 0.5);
    g.state.players[1].immunity = 0;
    g.input(0, Input { seq: 1, keys: key::ATTACK, item: Item::Blade, ..Default::default() });
    g.step();
    g.state.players[1].pos.y = -6.;
    g.step();
    let death = g.state.players[1].death.unwrap();
    assert_eq!(death.killer, Some(0));
    assert_eq!(death.weapon, Some(DamageSource::Blade));
    assert_eq!(death.cause, DamageSource::Void);
    for _ in 0..SPAWN_DELAY {
        g.step();
    }
    assert!(g.state.players[1].death.is_none());
}

#[test]
fn only_friendly_vent_bricks_get_reinforced() {
    let mut g = Game::new(Mode::Core);
    let at = g.state.arena.vents(Team::Tide)[0];
    assert_eq!(g.mining_ticks(at), Block::TideSeal.mining_ticks());
    g.terrain.set(at, Block::Tide);
    assert_eq!(g.mining_ticks(at), Block::Stone.mining_ticks());
    g.terrain.set(at, Block::Flare);
    assert_eq!(g.mining_ticks(at), Block::Flare.mining_ticks());
    let ordinary = at + glam::IVec3::X;
    g.terrain.set(ordinary, Block::Tide);
    assert_eq!(g.mining_ticks(ordinary), Block::Tide.mining_ticks());
}
