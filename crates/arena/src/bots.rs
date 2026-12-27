//! Bots plan on the deck, then use the same movement, raycasts, timers and inventory as players.
mod field;
mod sky;
use sky::Sky;

use crate::{
    world::{DECK, HALF_X, HALF_Z, Terrain, cell, center},
    *,
};
use glam::{IVec3, Vec3, ivec3, vec3};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Default, Clone)]
pub(crate) struct Brain {
    age: u32,
    sky: Sky,
    cover_ticks: u16,
    path: Vec<IVec3>,
    goal: IVec3,
    rethink: u32,
    last_pos: Vec3,
    stuck: u16,
    repair_at: u32,
    completed_flank: i32,
    aim_until: u32,
    next_salvo: u32,
    next_strike: u32,
}

impl Brain {
    pub fn respawn(&mut self) {
        *self = Self { next_salvo: self.next_salvo, ..Self::default() };
    }

    pub fn think(&mut self, id: usize, s: &State, w: &Terrain) -> Input {
        self.age += 1;
        let p = &s.players[id];
        let team = p.team();
        let other = team.other();
        let large = s.arena.front() > 0;
        let role = if large { (id / 2) % 8 } else { id / 2 };
        let mut order = Input::facing(p);
        order.item = Item::Blade;
        let carrying = s.carrying(id);
        let breached = s.holes[team as usize] > 0;
        // Stagger the two sentries without giving the same team the earlier shift every round.
        let shift = id as u32 ^ (s.round & 1);
        let defender = (role == 3 && (breached || (s.tick / HZ + shift * 4 + s.round * 3) % 46 < 30))
            || (role == 1 && breached && p.pos.distance(s.arena.home(team)) < 14.);
        let tick = s.tick;
        // A newly opened vent should be visible for a moment before a defender reacts.
        if !breached {
            self.repair_at = 0;
        } else if self.repair_at == 0 {
            self.repair_at = tick + 10 + shift;
        }
        let phase = tick + shift * 23 + s.round * 7;

        if p.vel.y < -15. && p.refill == 0 && w.trace(p.eye(), Vec3::NEG_Y, 5., false).is_some() {
            order.item = Item::Bucket;
            order.pitch = -1.56;
            order.keys = key::USE;
            return order;
        }
        let mut threat = None;
        let mut best = f32::INFINITY;
        for e in s.players.iter().filter(|e| e.alive() && e.team() != team) {
            // At 64 per side most potential targets are far away. Only trace a
            // ray if the candidate could outrank the nearest visible threat.
            let d2 = e.pos.distance_squared(p.pos);
            if d2 >= 23. * 23. {
                continue;
            }
            let dist = d2.sqrt();
            let priority = if dist < 3.3 && s.carrying(e.id) { dist - 6. } else { dist };
            if priority < best && w.visible(p.eye(), e.pos + Vec3::Y) {
                best = priority;
                threat = Some((e, dist));
            }
        }

        if threat.is_none_or(|(_, d)| d > 16.)
            && !breached
            && !carrying
            && s.flags[team as usize] == Flag::Home
            && let Some(job) = self.gear(p, s, w).or_else(|| self.trench(p, s, w))
        {
            return job;
        }

        if let Some((e, dist)) = threat {
            let diff = e.pos + Vec3::Y * 1.21 - p.eye();
            let behind = diff.dot(s.arena.home(team) - p.pos) < 0.;
            let rushing = ((role == 2 || (large && role == 6))
                && !carrying
                && !s.carrying(e.id)
                && (large || p.pos.distance(s.arena.home(other)) > 5.))
                || (defender && breached && phase % 90 < 42);
            if dist < 3.24 && (!carrying || !behind) && (!rushing || p.dive > 0) {
                order.look(diff);
                let block = p.dive == 0
                    && e.cooldown < 5
                    && e.item == Item::Blade
                    && phase % 70 < 11
                    && p.shield_lock == 0;
                if block {
                    order.keys = key::USE;
                } else {
                    if e.guarding || (role == 1 && !p.pack.blade) {
                        order.item = Item::Axe;
                    }
                    if p.cooldown == 0 && self.age >= self.next_strike {
                        self.next_strike = self.age + if order.item == Item::Axe { 31 } else { 21 };
                        order.keys = key::ATTACK;
                    }
                }
                if dist > 1.65 && movement::supported(w, p.pos + diff.flat().normalize_or_zero() * 0.6) {
                    order.keys |= key::FORWARD | key::SPRINT;
                }
                if phase % 64 < 3 && dist < 2.8 && p.grounded {
                    order.keys |= key::JUMP;
                }
                return order;
            }
            if defender
                && !carrying
                && dist > 5.
                && p.pos.distance(s.arena.home(team)) < 12.
                && s.holes[team as usize] == 0
            {
                let eta = dist / 41.;
                let lead = diff + e.vel.flat() * eta * 0.54 + Vec3::Y * (6. * eta * eta);
                order.look(lead + vec3(0., 0., (phase as f32 * 0.16).sin() * 0.69));
                order.item = Item::Bow;
                if p.draw < BOW_CHARGE {
                    order.keys = key::ATTACK;
                }
                return order;
            }
        }

        if !large && let Some(flank) = self.sky_route(p, s, w) {
            return flank;
        }

        if !large
            && role == 1
            && s.mode == Mode::Core
            && !defender
            && threat.is_none_or(|(_, d)| d > 5.)
            && let Some(siege) = self.bombard(p, s, w)
        {
            return siege;
        }

        if !carrying
            && !defender
            && threat.is_none_or(|(_, d)| d > 4.)
            && let Some(shelter) = self.shelter(p, s, w)
        {
            return shelter;
        }

        let mut goal = if s.mode == Mode::Flag { s.flag_pos(other) } else { s.arena.home(other) };
        let mut flank = role == 2;
        if defender {
            goal = s.arena.home(team) + vec3(-5., 0., 2.) * team.sign() as f32;
            if let Some((e, _)) = threat
                && e.pos.distance(s.arena.home(team)) < 12.
            {
                goal = e.pos;
            }
        }
        if s.mode == Mode::Flag {
            if carrying {
                goal = s.arena.home(team);
                if s.flags[team as usize] != Flag::Home && p.pos.distance(goal) < 5. {
                    goal = s.flag_pos(team);
                }
            } else if (role >= 2 || matches!(s.flags[other as usize], Flag::Held(_)))
                && s.flags[team as usize] != Flag::Home
            {
                goal = s.flag_pos(team);
                flank = false;
            } else if !defender && matches!(s.flags[other as usize], Flag::Held(_)) {
                goal = s.flag_pos(other) + Vec3::X * (team.sign() as f32 * 4.);
            }
        } else if defender && s.holes[team as usize] > 0 {
            let vent = s
                .arena
                .vents(team)
                .into_iter()
                .filter(|&v| !w.get(v).solid())
                .min_by_key(|&v| (p.eye().distance_squared(center(v)) * 100.) as i32)
                .unwrap_or_else(|| s.arena.vents(team)[0]);
            goal = center(vent) + (vent - s.arena.objective(team)).as_vec3() * 2.;
            if tick >= self.repair_at && p.bricks > 0 && p.eye().distance(center(vent)) < 5. {
                order.item = Item::Brick;
                // Aim through the gap at the inner anchor or the bottom lip.
                for dy in [0., -0.43, 0.42] {
                    order.look(center(vent) + Vec3::Y * dy - p.eye());
                    if w.trace(p.eye(), direction(order.yaw, order.pitch), world::REACH, false)
                        .is_some_and(|h| h.outside() == vent)
                    {
                        order.keys = key::USE;
                        return order;
                    }
                }
            }
        } else if !defender {
            let vent = s
                .arena
                .vents(other)
                .into_iter()
                .filter(|&v| w.get(v).solid())
                .min_by_key(|&v| (p.eye().distance_squared(center(v)) * 100.) as i32);
            if let Some(v) = vent {
                let face = (v - s.arena.objective(other)).as_vec3();
                goal = center(v) + face * 2.;
                if p.eye().distance(center(v)) < 5.4 {
                    order.look(center(v) - p.eye());
                    if let Some(h) = w.trace(p.eye(), direction(order.yaw, order.pitch), world::REACH, false)
                        && w.get(h.voxel).breakable()
                    {
                        order.item = Item::Axe;
                        order.keys = key::ATTACK;
                        return order;
                    }
                }
            }
        }
        if large {
            self.travel(p, w, goal, tick, false, &mut order);
            return order;
        }
        // Past the trestle, commit to the objective. A wall may force the route back
        // through the entry plane, which must not turn it around toward the same waypoint.
        let sign = (goal.x - p.pos.x).signum();
        let along = sign * (p.pos.x - 0.5);
        if along > 23. {
            self.completed_flank = sign as i32;
        }
        if along < -20. {
            self.completed_flank = 0;
        }
        if flank && self.completed_flank != sign as i32 && along.abs() < 23. && (goal.x - p.pos.x).abs() > 5.
        {
            let lane = if (id + s.round as usize).is_multiple_of(2) { -9. } else { 9. };
            let next = if along < -14. {
                -12.
            } else if along < 5. {
                6.
            } else {
                24.
            };
            goal = vec3(next * sign + 0.5, 9., lane + 0.5);
        }
        self.travel(p, w, goal, tick, flank, &mut order);
        order
    }

    /// At the middle island a raider can use a fixed gun and fire a single
    /// shell. Staying exposed while aiming gives defenders time to close in or shoot.
    fn bombard(&mut self, p: &Player, s: &State, w: &Terrain) -> Option<Input> {
        use crate::arsenal::{BARREL_LIFT, MUZZLE_SPEED};
        let side = p.team().other().sign();
        let here = cell(p.pos);
        if s.tick < self.next_salvo.max(HZ * 18)
            || !p.grounded
            || p.tnt == 0
            || p.wet
            || here.y != DECK + 1
            || here.x.abs() > 8
            || here.z.abs() > 2
        {
            return None;
        }
        let target = s.arena.objective(p.team().other()) - IVec3::X * side;
        if !w.get(target).solid() {
            return None;
        }
        let mut order = Input { item: Item::Tnt, ..Input::facing(p) };
        if let Some(index) = s.nearby_cannon(p.id, w) {
            let gun = &s.cannons[index];
            if gun.reload > 0 {
                return None;
            }
            let delta = center(target) - cannon_launch(gun).0;
            order.look(delta);
            // Lead gravity using the same semi-implicit step as projectiles.
            let mut pitch = order.pitch;
            for _ in 0..4 {
                let t = delta.xz_len() / (MUZZLE_SPEED * pitch.cos());
                pitch = (delta.y + 0.5 * CANNON_GRAVITY * t * (t + DT)).atan2(delta.xz_len());
            }
            order.pitch = pitch - BARREL_LIFT;
            if self.aim_until == 0 {
                self.aim_until = s.tick + 12;
            }
            if s.tick >= self.aim_until {
                order.keys = key::ATTACK;
                self.next_salvo = s.tick + HZ * 35;
                self.aim_until = 0;
            }
            return Some(order);
        }
        None
    }

    fn travel(&mut self, p: &Player, w: &Terrain, target: Vec3, tick: u32, flank: bool, out: &mut Input) {
        let here = cell(p.pos).with_y(DECK + 1);
        let front = w.arena.front();
        let mut goal = cell(target).with_y(DECK + 1);
        // Keep A* local to a single island. Squads fan out before they
        // reach the lip, then walk or build straight across the open gap.
        let mut offset = IVec3::ZERO;
        let mut crossing = false;
        if front > 0 {
            let side = here.x.signum();
            let toward_gap = goal.x * side < front;
            let lane = [1, -4, 12, -10, -1, 4, 7, 10][p.id / 2 % 8] * p.team().sign();
            if here.x.abs() < front || (here.x.abs() == front && toward_gap && here.z == lane) {
                crossing = true;
            } else {
                offset.x = side * front;
                if toward_gap {
                    goal = ivec3(offset.x, DECK + 1, lane);
                }
            }
        } else {
            goal = goal.clamp(ivec3(-43, 9, -18), ivec3(43, 9, 18));
        }
        if (p.pos - target).xz_len() < 0.68 {
            out.look(-p.pos.flat());
            return;
        }
        if (p.pos - self.last_pos).xz_len() < 0.024 {
            self.stuck = self.stuck.saturating_add(1);
        } else {
            self.stuck = 0;
        }
        self.last_pos = p.pos;
        let next = if crossing {
            self.path.clear();
            if goal.x != here.x {
                here + IVec3::X * (goal.x - here.x).signum()
            } else {
                here + IVec3::Z * (goal.z - here.z).signum()
            }
        } else {
            if self.goal != goal || self.rethink <= tick || self.path.is_empty() || self.stuck == 16 {
                self.goal = goal;
                self.path = route(w, here - offset, goal - offset, flank, p.id, offset);
                self.rethink = tick + 20 + (p.id / 2 % 8) as u32 * 2;
            }
            while self.path.last().is_some_and(|&n| (center(n) - p.pos).xz_len() < 0.54) {
                self.path.pop();
            }
            self.path.last().copied().unwrap_or(goal)
        };
        let aim = center(next);
        let dir = (aim - p.pos).flat().normalize_or_zero();
        out.look(dir);
        out.keys = key::FORWARD | key::SPRINT;
        let foot = cell(p.pos - Vec3::Y * 0.05);
        let floor = next - IVec3::Y;
        let obstacle = if w.get(next + IVec3::Y).solid() { next + IVec3::Y } else { next };
        if p.wet {
            out.keys |= key::JUMP;
        }
        if w.get(obstacle).solid() && obstacle.y as f32 >= p.pos.y - 0.2 {
            if obstacle.y == DECK + 1 && !w.get(obstacle + 2 * IVec3::Y).solid() {
                out.keys |= key::JUMP;
            } else if w.get(obstacle).breakable() {
                out.look(center(obstacle) - p.eye());
                out.keys = key::ATTACK;
                out.item = Item::Axe;
            }
        } else if p.grounded && p.pos.y < DECK as f32 + 0.9 {
            out.keys |= key::JUMP;
            if p.pos.y < DECK as f32 - 0.1 && p.bricks > 0 {
                out.pitch = -1.56;
                out.item = Item::Brick;
                out.keys = key::USE | key::JUMP;
            }
        } else if !w.get(floor).solid() && p.grounded && foot.y == DECK && !w.get(floor - IVec3::Y).solid() {
            out.item = Item::Brick;
            out.keys = key::SNEAK | key::USE | key::FORWARD;
            out.pitch = -0.93;
            if (p.bricks == 0 || self.stuck > 20) && !crossing {
                out.keys = key::JUMP | key::SPRINT | key::FORWARD;
            }
        } else if self.stuck > 10 {
            out.keys |= key::JUMP;
        }
    }
}

/// A* uses a weighted cost for missing floor and destructible walls. A gap is a building job,
/// not a permanent obstacle. Routes are consumed from the back and recomputed after edits.
fn route(w: &Terrain, start: IVec3, goal: IVec3, flank: bool, id: usize, offset: IVec3) -> Vec<IVec3> {
    const WIDTH: i32 = HALF_X * 2;
    const N: usize = (WIDTH * HALF_Z * 2) as usize;
    let index = |p: IVec3| ((p.z + HALF_Z) * WIDTH + p.x + HALF_X) as usize;
    let point = |i: usize| ivec3(i as i32 % WIDTH - HALF_X, DECK + 1, i as i32 / WIDTH - HALF_Z);
    if !Terrain::contains(start) || !Terrain::contains(goal) {
        return vec![];
    }
    let mut cost = vec![u16::MAX; N];
    let mut parent = vec![usize::MAX; N];
    let mut open = BinaryHeap::new();
    let mut path = vec![];
    cost[index(start)] = 0;
    // Resolve equal-cost routes from each team's side of the arena.
    let tie = |i: usize| if Team::of(id) == Team::Tide { i } else { N - 1 - i };
    open.push(Reverse((0, 0, tie(index(start)))));
    while let Some(Reverse((_, g, key))) = open.pop() {
        let i = tie(key);
        if i == index(goal) {
            let mut j = i;
            while j != index(start) {
                path.push(point(j) + offset);
                j = parent[j];
            }
            return path;
        }
        if g > cost[i] {
            continue;
        }
        let p = point(i);
        for d in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
            let n = p + d;
            if n.x.abs() > 44 || n.z.abs() > 19 || n.x * offset.x < 0 {
                continue;
            }
            let mut weight = 10;
            if !w.get(n + offset - IVec3::Y).solid() {
                weight += if flank { 9 } else { 38 };
            }
            for at in [n, n + IVec3::Y] {
                let b = w.get(at + offset);
                if !b.solid() {
                    continue;
                }
                weight += if b.breakable() { 48 } else { 800 };
            }
            if n.z == 0 && id / 2 == 1 {
                weight += 1;
            }
            let to = index(n);
            if g + weight < cost[to] {
                cost[to] = g + weight;
                parent[to] = i;
                let h = (goal - n).abs().element_sum() as u16 * 10;
                open.push(Reverse((g + weight + h, g + weight, tie(to))));
            }
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squads_build_multiple_lanes_from_both_mountain_islands() {
        let arena = Arena::Crags;
        let mut game = Game::on_map(Mode::Flag, arena);
        for _ in 0..15 * HZ {
            game.step();
        }
        for team in Team::ALL {
            let x = team.sign() * (arena.front() - 3);
            let lanes = (-12..=12).filter(|&z| game.terrain.get(ivec3(x, DECK, z)) == team.block()).count();
            assert!(lanes >= 2, "{team:?} built only {lanes} lanes");
        }
    }
}
