use glam::{Vec3, vec3};
use rift_arena::*;

#[test]
fn rear_approach_leaves_a_window_to_attack_on_every_difficulty() {
    for skill in [BotSkill::Easy, BotSkill::Normal, BotSkill::Hard] {
        let mut g = Game::new().with_skill(skill);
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
        for _ in 0..30 {
            g.step();
        }
        assert!(g.state.players[0].hp < HP);
    }
}

#[test]
fn runner_clears_a_visible_fuse_before_it_explodes() {
    for map in Arena::CLASSIC {
        let mut g = Game::on_map(map);
        g.join();
        g.state.players.truncate(2);
        let start = if map == Arena::Breakwater { 10.5 } else { 20.5 };
        g.state.players[0].pos = vec3(start, 9., 0.5);
        g.state.players[1].pos = vec3(start + 23., 9., 0.5);
        g.state.players[1].immunity = 0;
        g.input(0, Input { item: Item::Tnt, seq: 1, pitch: -0.38, keys: key::ACTION, ..Default::default() });
        for _ in 0..75 {
            g.step();
        }
        assert!(g.take_events().iter().any(|e| e.kind == Effect::Blast));
        assert_eq!(g.state.players[1].hp, HP);
    }
}

#[test]
fn orders_are_one_shot_team_scoped_and_expire() {
    let mut g = Game::new();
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
    let mut g = Game::practice_with_players(Arena::Sunvault, 2);
    g.state.players[0].pos = vec3(0.5, 9., 0.5);
    g.state.players[1].pos = vec3(3., 9., 0.5);
    g.state.players[1].immunity = 0;
    g.input(0, Input { seq: 1, keys: key::ACTION, item: Item::Blade, ..Default::default() });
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
