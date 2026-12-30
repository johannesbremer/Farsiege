use crate::{
    bots::{Brain, Targets},
    world::{Terrain, center},
    *,
};
use glam::{IVec3, Vec3};
use std::{cmp::Ordering, collections::BTreeSet};

pub struct Game {
    pub state: State,
    pub terrain: Terrain,
    pub(crate) sources: Vec<(IVec3, u32)>,
    pub(crate) iron_respawns: Vec<(IVec3, u32)>,
    pub(crate) flowing: BTreeSet<[i32; 3]>,
    pub(crate) next_shot: u32,
    pub(crate) water_dirty: bool,
    pub(crate) water_fronts: std::collections::VecDeque<Vec<world::Edit>>,
    events: Vec<Event>,
    brains: Vec<Brain>,
    targets: Targets,
    inputs: [Input; MAX_SLOTS],
    last_input: [u32; MAX_SLOTS],
    pending: [u16; MAX_SLOTS],
    pub(crate) using: [bool; MAX_SLOTS],
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    /// Start a full lobby of bots. Human connections take the least populated team's bot seats.
    pub fn new() -> Self {
        Self::on_map(Arena::default())
    }

    pub fn on_map(arena: Arena) -> Self {
        let state = State {
            skill: BotSkill::Normal,
            arena,
            tick: 0,
            countdown: 0,
            seats: vec![None; arena.slots()],
            round: 1,
            players: (0..arena.slots()).map(|i| Player::new(i, true, arena)).collect(),
            shots: Vec::new(),
            cannons: map::emplacements(arena),
            scores: [0; 2],
            flags: vec![Flag::Home; arena.flags_per_team() * 2],
            winner: None,
            ended: None,
            practice: false,
        };
        Self {
            inputs: std::array::from_fn(|i| state.players.get(i).map_or_else(Input::default, Input::facing)),
            state,
            terrain: Terrain::on_map(arena),
            sources: Vec::new(),
            iron_respawns: Vec::new(),
            flowing: BTreeSet::new(),
            next_shot: 1,
            water_dirty: false,
            water_fronts: Default::default(),
            events: Vec::new(),
            brains: vec![Brain::default(); MAX_SLOTS],
            targets: Targets::default(),
            last_input: [0; MAX_SLOTS],
            pending: [0; MAX_SLOTS],
            using: [false; MAX_SLOTS],
        }
    }

    pub fn practice() -> Self {
        Self::practice_on(Arena::default())
    }

    pub fn practice_on(arena: Arena) -> Self {
        Self::practice_with_players(arena, 1)
    }

    /// Training partners occupy normal opposing seats and are controlled by input,
    /// just like the trainee. They can take hits and get knocked back.
    pub fn practice_with_players(arena: Arena, count: usize) -> Self {
        let mut game = Self::on_map(arena);
        game.state.practice = true;
        game.state.players.truncate(count.clamp(1, arena.slots()));
        for _ in 0..game.state.players.len() {
            game.join();
        }
        game
    }

    // Keep slot IDs stable for projectiles and later joins. Vacant slots
    // have no body, controls, score or respawn timer.
    pub fn with_skill(mut self, skill: BotSkill) -> Self {
        self.state.skill = skill;
        for player in &mut self.state.players {
            if !player.human() {
                Self::fill(player, skill, self.state.arena);
            }
        }
        self
    }

    fn fill(player: &mut Player, skill: BotSkill, arena: Arena) {
        if skill == BotSkill::Off {
            *player = Player { vacant: true, hp: 0, ..Player::new(player.id, false, arena) };
        } else if player.vacant {
            *player = Player::new(player.id, true, arena);
        } else {
            player.bot = true;
        }
    }

    pub fn join(&mut self) -> Option<usize> {
        let mut count = [0; 2];
        for p in &self.state.players {
            if p.human() {
                count[p.team() as usize] += 1;
            }
        }
        let id =
            self.state.players.iter().filter(|p| !p.human()).min_by_key(|p| count[p.team() as usize])?.id;
        self.take_slot(id)
    }

    pub fn join_on(&mut self, team: Team) -> Option<usize> {
        let id = self.state.players.iter().find(|p| !p.human() && p.team() == team)?.id;
        self.take_slot(id)
    }

    fn take_slot(&mut self, id: usize) -> Option<usize> {
        self.drop_flag(id);
        self.state.players[id] = Player::new(id, false, self.state.arena);
        self.inputs[id] = Input::facing(&self.state.players[id]);
        self.last_input[id] = self.state.tick;
        self.pending[id] = 0;
        self.using[id] = false;
        Some(id)
    }

    pub fn leave(&mut self, id: usize) {
        if id >= self.state.players.len() {
            return;
        }
        self.drop_flag(id);
        Self::fill(&mut self.state.players[id], self.state.skill, self.state.arena);
        self.brains[id] = Brain::default();
        for p in &mut self.state.players {
            if p.assignment.is_some_and(|(_, caller, _)| caller == id) {
                p.assignment = None;
            }
        }
    }

    pub fn restart(&mut self) {
        let mut next = if self.state.practice {
            Game::practice_with_players(self.state.arena, self.state.players.len())
        } else {
            Game::on_map(self.state.arena)
        };
        next.state.seats = self.state.seats.clone();
        next.state.round = self.state.round + 1;
        for player in &mut next.state.players {
            player.custom_name = self.state.players[player.id].custom_name;
            player.bot = !self.state.players[player.id].human();
        }
        *self = next.with_skill(self.state.skill);
    }

    pub fn input(&mut self, id: usize, mut input: Input) -> bool {
        if !input.valid()
            || self.state.players.get(id).is_none_or(|p| !p.human())
            || input.seq < self.inputs[id].seq
        {
            return false;
        }
        if self.state.countdown > 0 {
            // Let players look around and choose gear, but never queue a pre-start action.
            input.keys = 0;
            input.craft = None;
            input.order = None;
            let p = &mut self.state.players[id];
            p.ack = input.seq;
            p.yaw = input.yaw;
            p.pitch = input.pitch;
            p.item = input.item;
        }
        // Coalescing input never advances the simulation. Keep taps shorter than one tick.
        self.pending[id] |= input.keys & key::ACTIONS;
        // A recipe is a one-shot edge, even if several packets arrive before the next tick.
        // Never repeat a purchase on a retransmit, or erase it with a movement-only packet.
        if input.seq == self.inputs[id].seq || self.inputs[id].craft.is_some() {
            input.craft = self.inputs[id].craft;
        }
        if input.seq == self.inputs[id].seq || self.inputs[id].order.is_some() {
            input.order = self.inputs[id].order;
        }
        self.inputs[id] = input;
        self.last_input[id] = self.state.tick;
        true
    }

    pub fn welcome(&self, id: usize) -> Frame {
        Frame {
            seat: Some(id),
            state: self.state.clone(),
            removed_arrows: vec![],
            edits: self.terrain.patch(),
            events: vec![],
        }
    }
    pub fn frame(&mut self) -> Frame {
        Frame {
            seat: None,
            removed_arrows: vec![],
            state: self.state.clone(),
            edits: self.terrain.take_edits(),
            events: self.take_events(),
        }
    }
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub(crate) fn emit(&mut self, kind: Effect, pos: Vec3, actor: usize, target: Option<usize>) {
        self.events.push(Event { kind, pos, actor, target });
    }

    fn team_orders(&mut self) {
        for p in &mut self.state.players {
            if p.assignment.is_some_and(|(_, _, until)| until <= self.state.tick) || !p.alive() {
                p.assignment = None;
            }
        }
        for id in 0..self.state.players.len() {
            let Some(order) = self.inputs[id].order.take() else { continue };
            let caller = &self.state.players[id];
            if !caller.human() || !caller.alive() || self.state.practice {
                continue;
            }
            let team = caller.team();
            let target = if order == TeamOrder::Defend { self.state.arena.home(team) } else { caller.pos };
            let responder = self
                .state
                .players
                .iter()
                .filter(|p| {
                    p.bot
                        && p.team() == team
                        && p.alive()
                        && !self.state.carrying(p.id)
                        && p.assignment.is_none_or(|(_, owner, _)| owner == id)
                })
                .min_by_key(|p| (p.assignment.is_none(), (p.pos.distance_squared(target) * 100.) as u32))
                .map(|p| p.id);
            if let Some(bot) = responder {
                for p in &mut self.state.players {
                    if p.assignment.is_some_and(|(_, caller, _)| caller == id) {
                        p.assignment = None;
                    }
                }
                self.state.players[bot].assignment = Some((order, id, self.state.tick + HZ * 12));
            }
        }
    }

    pub fn step(&mut self) {
        if self.state.countdown > 0 {
            self.state.countdown -= 1;
            return;
        }
        self.state.tick += 1;
        if let Some(end) = self.state.ended {
            if self.state.tick - end >= RESET_TICKS {
                self.restart();
            }
            return;
        }

        // An occupied deposit stays empty until everyone moves clear. Never replace a build.
        self.iron_respawns.retain_mut(|(at, due)| {
            if self.state.tick < *due {
                return true;
            }
            if self.terrain.get(*at) != Block::Air
                || self.state.players.iter().any(|p| p.alive() && movement::intersects(p.pos, *at))
            {
                *due = self.state.tick + HZ;
                return true;
            }
            self.terrain.set(*at, Block::Iron);
            self.water_dirty = true;
            false
        });

        self.team_orders();
        let n = self.state.players.len();
        let mut orders = [Input::default(); MAX_SLOTS];
        for (i, order) in orders.iter_mut().enumerate().take(n) {
            let p = &mut self.state.players[i];
            if p.vacant {
                continue;
            }
            if !p.alive() {
                // Acknowledge and discard controls while passive motion continues.
                p.ack = self.inputs[i].seq;
                p.respawn = p.respawn.saturating_sub(1);
                if p.respawn == 0 {
                    *p = Player {
                        custom_name: p.custom_name,
                        kills: p.kills,
                        deaths: p.deaths,
                        captures: p.captures,
                        ack: p.ack,
                        ..Player::new(i, p.bot, self.state.arena)
                    };
                    self.brains[i].respawn();
                    self.events.push(Event { kind: Effect::Respawn, pos: p.pos, actor: i, target: None });
                }
                *order = Input { seq: p.ack, ..Input::facing(p) };
                self.inputs[i] = *order;
                self.pending[i] = 0;
                continue;
            }

            for timer in [&mut p.cooldown, &mut p.use_delay, &mut p.immunity, &mut p.dive, &mut p.refill] {
                *timer = timer.saturating_sub(1);
            }
            if p.hp < HP && self.state.tick >= p.heal_at {
                p.hp = (p.hp + HP / 20).min(HP);
                p.heal_at = self.state.tick + 2 * HZ;
            }
            if self.state.tick.is_multiple_of(HZ * 7) {
                p.tnt = MAX_TNT.min(p.tnt + 1);
            }
            if self.state.tick.is_multiple_of(HZ * 3) {
                p.bricks = MAX_BRICKS.min(p.bricks + 3);
            }
            if p.human() {
                *order = self.inputs[i];
                self.inputs[i].craft = None;
                order.keys |= std::mem::take(&mut self.pending[i]);
                if self.state.tick - self.last_input[i] > 12 {
                    order.keys = 0;
                }
            }
        }
        // Every bot observes the same pre-action state, regardless of its seat number.
        self.targets.refresh(&self.state, &self.terrain);
        for (i, p) in self.state.players.iter().enumerate() {
            if p.alive() && p.bot {
                orders[i] = self.brains[i].think_with(i, &self.state, &self.terrain, &self.targets);
            }
        }
        for (p, order) in self.state.players.iter_mut().zip(orders.iter()) {
            if !p.alive() {
                continue;
            }
            p.ack = order.seq;
            p.yaw = order.yaw;
            p.pitch = order.pitch;
            p.item = order.item;
            if let Some(recipe) = order.craft
                && recipe.craft(p)
            {
                self.events.push(Event {
                    kind: Effect::Craft(recipe),
                    pos: p.pos,
                    actor: p.id,
                    target: None,
                });
            }
            p.sneaking = order.held(key::SNEAK);
        }
        // Rotating the first seat alone still favors adjacent ids in 7/8 of duels.
        // Reverse the entire order on the second tick of each pair, then rotate.
        let phase = self.state.tick as usize - 1;
        let start = phase / 2 + self.state.round as usize;
        for j in 0..n {
            let index = if phase.is_multiple_of(2) { j } else { n - 1 - j };
            let id = (start + index) % n;
            if self.state.players[id].alive() && self.state.players[id].respawn == 0 {
                self.act(id, orders[id]);
                self.using[id] = orders[id].held(key::ACTION);
            }
        }
        self.water_tick();
        for (id, order) in orders.iter().enumerate().take(n) {
            let carrying = self.state.carrying(id);
            let player = &mut self.state.players[id];
            let motion = movement::advance(player, &self.terrain, *order, carrying);
            if !player.alive() {
                continue;
            }
            let pos = player.pos;
            if motion.saved {
                player.dive = DIVE_TICKS;
            }
            if motion.spring {
                self.emit(Effect::Spring, pos, id, None);
            }
            if motion.saved {
                self.emit(Effect::Save, pos, id, None);
            }
            if pos.y < -4. || (self.state.arena == Arena::Breakwater && pos.y <= SEA_LEVEL) {
                self.damage(id, HP * 2, Vec3::ZERO, None, DamageSource::Void);
            } else if motion.fall_damage > 0 {
                self.damage(id, motion.fall_damage, Vec3::ZERO, None, DamageSource::Fall);
            }
        }
        self.projectiles();
        self.flags();
        self.check_result();
    }

    pub(crate) fn damage(
        &mut self,
        id: usize,
        amount: i16,
        impulse: Vec3,
        from: Option<usize>,
        cause: DamageSource,
    ) {
        let p = &mut self.state.players[id];
        if !p.alive() || (from.is_some() && p.immunity > 0 && from != Some(id)) {
            return;
        }
        if let Some(attacker) = from.filter(|&x| x != id) {
            p.last_hit = Some((attacker, self.state.tick, cause));
        }
        // Armor protects against weapons and blasts, never gravity or the void.
        let amount = if p.pack.plate && from.is_some() {
            (amount * (100 - crafting::PLATE_REDUCTION) + 50) / 100
        } else {
            amount
        };
        p.hp = (p.hp - amount).max(0);
        p.heal_at = self.state.tick + 5 * HZ;
        if matches!(cause, DamageSource::Blade | DamageSource::Axe | DamageSource::Arrow) {
            // Keep strafing momentum. A head-on sprint can soften a hit, but cannot
            // cancel it. Bound repeated launches without slowing a faster escape.
            let axis = impulse.flat().normalize_or_zero();
            let along = p.vel.dot(axis);
            let push = impulse.xz_len() + (along * 0.25).clamp(-1.9, 2.);
            p.vel += axis * (push - along).max(0.);
            p.vel.y += impulse.y.min((4.7 - p.vel.y).max(0.));
        } else {
            p.vel += impulse;
        }
        p.vel = p.vel.clamp_length_max(40.);
        if impulse.length_squared() > 0.1 {
            p.knock = 6;
        }
        let pos = p.pos;
        let dead = !p.alive();
        self.emit(Effect::Damage, pos, from.unwrap_or(id), Some(id));
        if !dead {
            return;
        }
        if let Some(i) = self.state.flags.iter().position(|f| *f == Flag::Held(id)) {
            self.return_flag_home(i);
        }
        let p = &mut self.state.players[id];
        p.respawn = SPAWN_DELAY;
        p.deaths += 1;
        p.draw = 0;
        let hit = p.last_hit.filter(|(_, t, _)| self.state.tick - t < HZ * 5);
        let credit = hit.map(|(killer, _, _)| killer);
        p.death = Some(Death { killer: credit, weapon: hit.map(|(_, _, weapon)| weapon), cause });
        if let Some(killer) = credit {
            self.state.players[killer].kills += 1;
            self.emit(Effect::Frag, pos, killer, Some(id));
        } else {
            self.emit(Effect::Fall, pos, id, None);
        }
    }

    fn return_flag_home(&mut self, i: usize) {
        self.state.flags[i] = Flag::Home;
        self.emit(Effect::Return, self.state.flag_pos(i), Team::of(i) as usize, None);
    }

    fn drop_flag(&mut self, id: usize) {
        let player = &self.state.players[id];
        if let Some(f) = self.state.flags.iter_mut().find(|f| **f == Flag::Held(id)) {
            let ground = self.terrain.trace(player.pos + Vec3::Y * 0.2, Vec3::NEG_Y, 40., false);
            *f = if let Some(hit) = ground {
                let at = if self.terrain.get(hit.voxel).full() {
                    center(hit.voxel) + Vec3::Y * 0.5
                } else {
                    player.pos + Vec3::Y * (0.2 - hit.distance)
                };
                Flag::Dropped(at, (HZ * 15) as u16)
            } else {
                Flag::Home
            };
        }
    }

    fn flags(&mut self) {
        for i in 0..self.state.flags.len() {
            let team = Team::of(i);
            if let Flag::Dropped(p, t) = self.state.flags[i] {
                if t <= 1 || !movement::supported(&self.terrain, p) {
                    self.return_flag_home(i);
                } else {
                    self.state.flags[i] = Flag::Dropped(p, t - 1);
                }
            }
            if matches!(self.state.flags[i], Flag::Held(_)) {
                continue;
            }
            let pos = self.state.flag_pos(i);
            // Recoveries take precedence when both teams touch a dropped flag on the same tick.
            let touching = self.state.players.iter().filter(|p| {
                p.alive()
                    && (p.team() == team || !self.state.carrying(p.id))
                    && p.pos.distance(pos) < 1.35
                    && self.terrain.visible(p.eye(), pos + Vec3::Y * 0.8)
            });
            let dropped = self.state.flags[i] != Flag::Home;
            let candidate = touching.filter(|p| dropped || p.team() != team).min_by_key(|p| p.team() != team);
            if let Some(p) = candidate {
                if p.team() == team {
                    self.state.flags[i] = Flag::Home;
                    self.emit(Effect::Return, pos, p.id, None);
                } else {
                    self.state.flags[i] = Flag::Held(p.id);
                    self.emit(Effect::Steal, pos, p.id, None);
                }
            }
        }
        for enemy in 0..self.state.flags.len() {
            let team = Team::of(enemy).other();
            let own = team as usize;
            if let Flag::Held(id) = self.state.flags[enemy] {
                let p = &mut self.state.players[id];
                if p.pos.distance(self.state.arena.home(team)) < 1.65
                    && self.terrain.visible(p.eye(), self.state.arena.home(team) + Vec3::Y * 0.8)
                {
                    self.state.scores[own] += 1;
                    self.state.flags[enemy] = Flag::Home;
                    p.captures += 1;
                    self.emit(Effect::Capture, self.state.arena.home(team), id, None);
                }
            }
        }
    }

    fn check_result(&mut self) {
        let timeout = !self.state.practice && self.state.tick >= ROUND_TICKS;
        let complete = self.state.scores.iter().any(|&score| score >= FLAG_LIMIT);
        if !timeout && !complete {
            return;
        }
        self.state.ended = Some(self.state.tick);
        self.state.winner = match self.state.scores[0].cmp(&self.state.scores[1]) {
            Ordering::Greater => Some(Team::Tide),
            Ordering::Less => Some(Team::Flare),
            Ordering::Equal => None,
        };
        if let Some(team) = self.state.winner {
            self.emit(Effect::Win, self.state.arena.home(team), team as usize, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summit_flags_are_independent_and_simultaneous_scores_end_the_round() {
        let mut g = Game::on_map(Arena::Summit);
        let a = g.state.flag_pos(1);
        let c = g.state.flag_pos(5);
        g.state.players[0].pos = a;
        g.flags();
        g.state.players[0].pos = c;
        g.flags();
        assert_eq!(g.state.flags[1], Flag::Held(0));
        assert_eq!(g.state.flags[5], Flag::Home);
        g.state.players[2].pos = c;
        g.flags();
        assert_eq!(g.state.flags[5], Flag::Held(2));
        g.drop_flag(2);
        assert!(matches!(g.state.flags[5], Flag::Dropped(_, _)));
        g.state.players[1].pos = c;
        g.flags();
        assert_eq!(g.state.flags[5], Flag::Home);
        assert_eq!(g.state.flags[1], Flag::Held(0));
        g.flags();
        for id in [0, 2] {
            g.state.players[id].pos = Arena::Summit.home(Team::Tide);
        }
        g.state.scores[0] = FLAG_LIMIT - 1;
        g.flags();
        g.check_result();
        assert_eq!(g.state.scores[0], FLAG_LIMIT + 1);
        assert_eq!(g.state.winner, Some(Team::Tide));
        assert_eq!(g.state.flags, [Flag::Home; 6]);
    }

    #[test]
    fn timed_round_ends_at_one_hour() {
        let mut game = Game::new().with_skill(BotSkill::Off);
        game.state.tick = 60 * 60 * HZ - 2;
        game.step();
        assert_eq!(game.state.ended, None);
        game.step();
        assert_eq!(game.state.ended, Some(60 * 60 * HZ));
    }

    #[test]
    fn killing_a_carrier_returns_only_their_carried_flag_immediately() {
        let mut g = Game::new();
        g.state.players[0].immunity = 0;
        g.state.flags = vec![Flag::Held(1), Flag::Held(0)];
        g.damage(0, HP, Vec3::ZERO, Some(1), DamageSource::Blade);
        assert_eq!(g.state.flags, [Flag::Held(1), Flag::Home]);
        assert_eq!(g.state.flag_pos(Team::Flare as usize), g.state.arena.home(Team::Flare));
    }

    #[test]
    fn lethal_knockback_carries_the_view_over_the_edge_until_respawn() {
        let mut g = Game::practice_on(Arena::Crags);
        let p = &mut g.state.players[0];
        p.pos = vec3(-20.5, 9., 0.5);
        let start = p.pos;
        let aim = p.dir();
        g.damage(0, HP, vec3(6., 4.7, 0.), None, DamageSource::Blade);
        for tick in 1..SPAWN_DELAY {
            assert!(g.input(
                0,
                Input {
                    seq: tick.into(),
                    keys: key::FORWARD | key::JUMP | key::SNEAK | key::ACTION,
                    item: Item::Tnt,
                    yaw: 1.5,
                    ..Default::default()
                }
            ));
            g.step();
            let p = &g.state.players[0];
            assert_eq!(p.respawn, SPAWN_DELAY - tick);
            assert_eq!(p.hp, 0);
            assert_eq!(p.deaths, 1);
            assert_eq!(p.dir(), aim);
            assert_eq!(p.pos.z, start.z);
            assert!(g.state.shots.is_empty());
            if tick == 4 {
                assert!(p.pos.x > start.x && p.pos.y > start.y);
            }
        }
        assert!(g.state.players[0].pos.y < -4.);
        g.step();
        assert_eq!(g.state.players[0].hp, HP);
        assert_eq!(g.state.players[0].pos, Arena::Crags.spawn(0));
        assert!(g.state.players[0].death.is_none());
        g.step();
        assert!(g.state.shots.is_empty());
    }

    #[test]
    fn healing_waits_for_a_damage_free_interval_and_stops_at_full_health() {
        let mut g = Game::practice();
        let hurt = |g: &mut Game| g.damage(0, 6, Vec3::ZERO, None, DamageSource::Fall);
        hurt(&mut g);
        for _ in 0..4 * HZ {
            g.step();
        }
        hurt(&mut g);
        for _ in 1..5 * HZ {
            g.step();
        }
        assert_eq!(g.state.players[0].hp, HP - 12);
        g.step();
        assert_eq!(g.state.players[0].hp, HP - 7);
        for _ in 1..2 * HZ {
            g.step();
        }
        assert_eq!(g.state.players[0].hp, HP - 7);
        g.step();
        assert_eq!(g.state.players[0].hp, HP - 2);
        for _ in 0..4 * HZ {
            g.step();
        }
        assert_eq!(g.state.players[0].hp, HP);
    }
}
