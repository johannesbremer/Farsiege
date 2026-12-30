//! Bots plan on the deck, then use the same movement, raycasts, timers and inventory as players.
mod field;
mod imported;
mod sky;
mod tactics;
use sky::Sky;

use crate::{
    world::{DECK, HALF_X, HALF_Z, Terrain, cell, center},
    *,
};
use glam::{IVec3, Vec3, ivec3, vec3};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Clone)]
struct Salvo {
    mount: usize,
    ready: u32,
    abandon: u32,
    remaining: Option<u8>,
}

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
    crossing_lane: Option<i32>,
    focus: Option<usize>,
    ready_at: u32,
    seen_at: u32,
    completed_flank: i32,
    salvo: Option<Salvo>,
    next_salvo: u32,
    next_strike: u32,
    next_arrow: u32,
    volley: u32,
    misstep: u8,
    drift: u16,
}

// Two low routes for runners. Archers share staggered ramps across waves.
fn crossing_lane(p: &Player) -> i32 {
    let lanes = if (p.id / 16).is_multiple_of(2) {
        [2, -4, 12, -10, -2, 4, 7, 10]
    } else {
        [2, -6, 11, -9, -2, 6, 8, 9]
    };
    lanes[p.id / 2 % 8] * p.team().sign()
}

fn on_span(w: &Terrain, p: &Player) -> bool {
    let foot = cell(p.pos - Vec3::Y * 0.05);
    p.grounded
        && w.get(foot).solid()
        && [IVec3::X, IVec3::Z].into_iter().any(|d| !w.get(foot + d).solid() && !w.get(foot - d).solid())
}

fn lead(p: &Player, e: &Player, volley: u32, skill: BotSkill) -> Vec3 {
    // Iterate time of flight at full draw. Never consult future inputs.
    let delta = e.pos + Vec3::Y * 1.1 - p.eye();
    let mut aim = delta;
    for _ in 0..3 {
        let t = aim.length() / 41.;
        aim = delta + e.vel.flat() * t + Vec3::Y * (6. * t * (t + DT));
    }
    // A repeatable angular miss, fixed throughout this draw.
    let seed = (p.id as u32 * 37 + volley * 71 + p.deaths as u32 * 13) as f32;
    let side = Vec3::Y.cross(delta).normalize_or_zero();
    let spread = match skill {
        BotSkill::Easy => 1.85,
        BotSkill::Hard => 0.62,
        _ => 1.,
    };
    aim + spread
        * (side * (seed + 1.).sin() + Vec3::Y * (seed * 1.71 + 0.3).sin() * 0.72)
        * (0.16 + delta.length() * 0.043)
}

// Shared only during the read-only planning phase. Preserve roster order for ties.
struct Target {
    id: usize,
    pos: Vec3,
    narrow: bool,
    gunner: bool,
    carrying: bool,
    loud: bool,
}

#[derive(Default)]
pub(crate) struct Targets {
    teams: [Vec<Target>; 2],
    cannon_operators: Vec<Option<usize>>,
    gunners: [Option<usize>; 2],
}

impl Targets {
    fn occupied_by_other(&self, index: usize, id: usize) -> bool {
        self.cannon_operators[index].is_some_and(|operator| operator != id)
    }

    pub(crate) fn refresh(&mut self, s: &State, w: &Terrain) {
        for team in &mut self.teams {
            team.clear();
        }
        let preferred = if s.arena.front() > 0 { 7 } else { 1 };
        self.gunners = [None; 2];
        for p in s.players.iter().filter(|p| p.bot) {
            let gunner = &mut self.gunners[p.team() as usize];
            if gunner.is_none() || p.id / 2 == preferred {
                *gunner = Some(p.id);
            }
        }
        self.cannon_operators.clear();
        self.cannon_operators.resize(s.cannons.len(), None);
        for e in s.players.iter().filter(|e| e.alive()) {
            let contender = self.gunners[e.team() as usize] == Some(e.id)
                && e.grounded
                && e.tnt > 0
                && !e.wet
                && e.assignment.is_none()
                && !s.carrying(e.id);
            let mount =
                if e.human() || e.item == Item::Tnt || contender { s.nearby_cannon(e.id, w) } else { None };
            if let Some(index) = mount {
                // Humans have priority, then bots already aiming. Roster order breaks ties.
                let priority = |p: &Player| (p.human(), p.item == Item::Tnt);
                let operator = &mut self.cannon_operators[index];
                if operator.is_none_or(|id| priority(e) > priority(&s.players[id])) {
                    *operator = Some(e.id);
                }
            }
            let gunner = e.item == Item::Tnt && mount.is_some();
            self.teams[e.team() as usize].push(Target {
                id: e.id,
                pos: e.pos,
                narrow: gunner || on_span(w, e),
                gunner,
                carrying: s.carrying(e.id),
                loud: e.cooldown > 0 || e.vel.xz_len() > 4.,
            });
        }
    }
}

impl Brain {
    pub fn respawn(&mut self) {
        *self = Self { next_salvo: self.next_salvo, ..Self::default() };
    }

    #[cfg(test)]
    pub fn think(&mut self, id: usize, s: &State, w: &Terrain) -> Input {
        let mut targets = Targets::default();
        targets.refresh(s, w);
        self.think_with(id, s, w, &targets)
    }

    pub fn think_with(&mut self, id: usize, s: &State, w: &Terrain, targets: &Targets) -> Input {
        let mut order = self.plan(id, s, w, targets);
        if order.item != Item::Tnt {
            self.salvo = None;
        }
        let p = &s.players[id];
        // A brief wrong strafe on an exposed span. Actual support, momentum,
        // collision and recovery are handled by ordinary player movement.
        if self.misstep == 0
            && order.held(key::FORWARD)
            && !order.held(key::JUMP | key::SNEAK)
            && p.grounded
            && p.vel.xz_len() > 1.
            && !s.carrying(id)
            && on_span(w, p)
            && {
                let foot = cell(p.pos - Vec3::Y * 0.05);
                [IVec3::X, IVec3::Z].into_iter().any(|d| {
                    [foot + d, foot - d]
                        .into_iter()
                        .all(|edge| (0..4).all(|n| !w.get(edge - IVec3::Y * n).solid()))
                })
            }
        {
            let odds = match s.skill {
                BotSkill::Easy => 600,
                BotSkill::Normal => 2400,
                BotSkill::Hard => 7200,
                BotSkill::Off => return order,
            };
            let mut roll =
                s.tick.wrapping_add((id as u32 + 1) * 7919).wrapping_add(s.round.wrapping_mul(65537));
            roll = (roll ^ (roll >> 16)).wrapping_mul(0x7feb352d);
            roll = (roll ^ (roll >> 15)).wrapping_mul(0x846ca68b);
            roll ^= roll >> 16;
            if roll.is_multiple_of(odds) {
                self.drift = if roll >> 31 == 0 { key::LEFT } else { key::RIGHT };
                self.misstep = 7;
            }
        }
        if self.misstep > 0 {
            self.misstep -= 1;
            order.keys = self.drift;
            order.yaw = p.yaw;
            order.craft = None;
        }
        Self::avoid_fire(p, s, w, &mut order);
        order
    }

    fn plan(&mut self, id: usize, s: &State, w: &Terrain, targets: &Targets) -> Input {
        self.age += 1;
        let p = &s.players[id];
        let team = p.team();
        let other = team.other();
        // Concentrate part of each wave on one flank. The opposing wave
        // takes the rotationally opposite route, leaving room to slip past.
        let lane = if s.arena.flags_per_team() > 1 && (id / 2).is_multiple_of(3) {
            0
        } else {
            (id / 2 + id / 32) % s.arena.flags_per_team()
        };
        let attack = lane * 2 + other as usize;
        let guard = ((id / 16) % s.arena.flags_per_team()) * 2 + team as usize;
        let recover = s.missing_flag(team).unwrap_or(guard);
        let large = s.arena.front() > 0;
        let role = if large { (id / 2) % 8 } else { id / 2 };
        let mut order = Input::facing(p);
        order.item = Item::Blade;
        let carrying = s.carrying(id);
        self.crossing_lane = None;
        let wing = s.arena.imported() && matches!(role, 1 | 5 | 7);
        let crowded = s.arena.slots() >= 48;
        // Stagger the two sentries without giving the same team the earlier shift every round.
        let shift = id as u32 ^ (s.round & 1);
        let assignment = p.assignment.map(|(task, caller, _)| (task, caller));
        // Cap standing guards at two per side. Other squads reinforce on demand.
        let on_guard = role == 3
            && (s.arena.slots() < 48 || id < 32)
            && (s.tick / HZ + shift * 4 + s.round * 3) % 46 < 30;
        let defender = assignment.map_or(on_guard, |(task, _)| task == TeamOrder::Defend);
        let tick = s.tick;
        let phase = tick + shift * 23 + s.round * 7;

        let save_range = match s.skill {
            BotSkill::Easy => 2.8,
            BotSkill::Hard => 5.6,
            _ => 5.,
        };
        if p.vel.y < -15. && p.refill == 0 && w.trace(p.eye(), Vec3::NEG_Y, save_range, false).is_some() {
            order.item = Item::Bucket;
            order.pitch = -1.56;
            order.keys = key::ACTION;
            return order;
        }
        if let Some(evade) = Self::evade(p, s, w) {
            return evade;
        }
        let mut threat = None;
        let mut shot = None;
        let bow_range = if large { 72. } else { 36. };
        let mut best_shot = f32::INFINITY;
        let mut best = f32::INFINITY;
        let forward = p.dir().flat();
        for candidate in &targets.teams[other as usize] {
            // At 64 per side most potential targets are far away. Only trace a
            // ray if the candidate could outrank the nearest visible threat.
            let d2 = candidate.pos.distance_squared(p.pos);
            if d2 >= bow_range * bow_range {
                continue;
            }
            let dist = d2.sqrt();
            let audible = dist < 3.3 || (dist < 10. && candidate.loud);
            if !audible && (candidate.pos - p.pos).flat().dot(forward) < -0.15 * dist {
                continue;
            }
            let e = &s.players[candidate.id];
            let priority = if dist < 3.3 && candidate.carrying && (!crowded || role == 3 || role == 5) {
                dist - 6.
            } else {
                dist
            };
            let gunner = candidate.gunner;
            let narrow = candidate.narrow || e.pos.y > p.pos.y + 5.;
            let score = dist
                - if gunner { 30. } else { 0. }
                - if narrow { 19. } else { 0. }
                - if candidate.carrying { 10. } else { 0. };
            let close = dist < 23. && priority < best;
            let ranged = dist > 5. && score < best_shot;
            if !(close || ranged) || !w.visible(p.eye(), e.pos + Vec3::Y) {
                continue;
            }
            if ranged {
                shot = Some((e, narrow));
                best_shot = score;
            }
            if close {
                best = priority;
                threat = Some((e, dist));
            }
        }

        if assignment.is_none()
            && threat.is_none_or(|(_, d)| d > 16.)
            && !carrying
            && s.flags[recover] == Flag::Home
            && let Some(job) = self.gear(p, s, w).or_else(|| self.trench(p, s, w))
        {
            return job;
        }

        // Commit to the battery after gearing up, before building a bridge.
        if targets.gunners[team as usize] == Some(id)
            && !carrying
            && assignment.is_none()
            && !defender
            && threat.is_none_or(|(_, d)| d > 5.)
            && let Some(siege) = self.bombard(p, s, w, targets)
        {
            return siege;
        }

        if let Some((e, dist)) = threat {
            let diff = e.pos + Vec3::Y * 1.21 - p.eye();
            let behind = diff.dot(s.arena.home(team) - p.pos) < 0.;
            // Front-line squads stay on the attack. Only the interception squad
            // doubles back when a runner slips past the home guard.
            let pressing = crowded
                && role != 3
                && role != 5
                && p.pos.distance(s.arena.home(team)) < 15.
                && !s.carrying(e.id);
            let rushing = pressing
                || (wing && s.arena.flags_per_team() > 1 && role != 5 && !s.carrying(e.id))
                || ((role == 2 || (large && role == 6))
                    && !carrying
                    && !s.carrying(e.id)
                    && (large || p.pos.distance(s.flag_pos(attack)) > 5.));
            if dist < 3.24 && (!carrying || (!crowded && !behind)) && (!rushing || p.dive > 0) {
                order.look(diff);
                if !self.acquire(p, e, s, &mut order) {
                    return order;
                }
                if role == 1 && !p.pack.blade {
                    order.item = Item::Axe;
                }
                if p.cooldown == 0 && self.age >= self.next_strike {
                    self.next_strike = self.age
                        + match s.skill {
                            BotSkill::Easy => 34,
                            BotSkill::Hard => 15,
                            _ => 21,
                        }
                        + if order.item == Item::Axe { 10 } else { 0 };
                    order.keys = key::ACTION;
                }
                if dist > 1.65 && movement::supported(w, p.pos + diff.flat().normalize_or_zero() * 0.6) {
                    order.keys |= key::FORWARD | key::SPRINT;
                }
                if phase % 64 < 3 && dist < 2.8 && p.grounded {
                    order.keys |= key::JUMP;
                }
                return order;
            }
        }

        if !carrying && let Some((task, caller)) = assignment {
            let goal = match task {
                TeamOrder::Defend => s.arena.home(team) + Vec3::X * (-4. * team.sign() as f32),
                TeamOrder::Escort => s.players[caller].pos + Vec3::Z * 1.5,
                TeamOrder::Push => s.flag_pos(attack),
                TeamOrder::Bridge => s.arena.home(other).with_z(s.players[caller].pos.z),
            };
            if task == TeamOrder::Bridge {
                self.crossing_lane = Some(goal.z.floor().clamp(-10., 10.) as i32);
            }
            let en_route = match task {
                TeamOrder::Push => p.pos.distance(goal) > 6.,
                TeamOrder::Defend => p.pos.distance(goal) > 4.,
                TeamOrder::Escort | TeamOrder::Bridge => true,
            };
            if en_route {
                self.travel(p, w, goal, tick, false, &mut order);
                return order;
            }
        }
        // Builders keep moving through the climb. Once above the lane they can
        // shoot between extensions, or commit to a water landing below.
        let builder = s.arena != Arena::Breakwater
            && !s.arena.imported()
            && (id / 2 == 2 || (large && id / 2 == 6))
            && (!large || p.deaths.is_multiple_of(2));
        if builder
            && matches!(self.sky, Sky::Cross)
            && p.grounded
            && (p.pos.x - 0.5).abs() < s.arena.offset() as f32 + 4.5
            && p.refill == 0
            && let Some(enemy) = s.players.iter().find(|e| {
                e.alive()
                    && p.team() != e.team()
                    && p.pos.y - e.pos.y >= 7.
                    && (p.pos - e.pos).xz_len() < 5.6
                    && (p.pos.z - e.pos.z).abs() > 1.4
                    && movement::supported(w, e.pos)
            })
        {
            self.sky = Sky::Dive(enemy.pos);
        }
        // Long bridge spans can start far beyond bow range. Climb again
        // when an incoming arrow is headed down this lane, with a height cap.
        if large
            && builder
            && matches!(self.sky, Sky::Cross)
            && p.grounded
            && p.pos.y < 23.
            && (p.pack.stairs > 0 || Recipe::Stairs.available(p))
            && s.shots.iter().any(|a| {
                if a.kind != ShotKind::Arrow || Team::of(a.owner) == team {
                    return false;
                }
                let gap = p.pos + Vec3::Y - a.pos;
                let t = gap.dot(a.vel) / a.vel.length_squared().max(1.);
                (0.0..0.8).contains(&t) && (gap - a.vel * t + Vec3::Y * 6. * t * t).length_squared() < 9.
            })
        {
            self.sky = Sky::Rise(24.);
        }
        let elevated =
            matches!(self.sky, Sky::Cross) && (p.pos.x - 0.5).abs() < s.arena.offset() as f32 + 4.5;
        let support = large
            && !wing
            && !matches!(role, 0 | 4)
            && !defender
            && !carrying
            && (!builder || matches!(self.sky, Sky::Done));
        let foot = cell(p.pos - Vec3::Y * 0.05);
        let ramp = !s.arena.imported()
            && support
            && p.grounded
            && foot.y >= DECK
            && foot.x.abs() <= s.arena.front()
            && foot.z == crossing_lane(p)
            && s.flags[recover] == Flag::Home;
        if ramp {
            // Stagger firing positions and climb above the current target when possible.
            let rival_height = shot.map_or(0, |(enemy, _)| enemy.pos.y.ceil() as i32);
            let base = [0, 6, 12, 8, 0, 9, 14, 11][role];
            let height = (DECK + base).max(rival_height + 3).min(DECK + 16);
            let ahead = foot - IVec3::X * team.sign();
            if foot.y < height
                && !w.get(ahead).solid()
                && self.stuck < 16
                && (p.pack.stairs > 0 || Recipe::Stairs.available(p))
                && p.draw == 0
            {
                return self.extend_lane(p, w, Item::Stair);
            }
        }
        let ready = p.cooldown == 0 && tick >= self.next_arrow;
        let perch = ramp && foot.y >= DECK + 6;
        if !carrying
            && p.grounded
            && (perch || ready)
            && (!support || ramp || threat.is_some() || p.draw > 0 || foot.x.abs() < s.arena.front())
            && p.pos.distance(s.flag_pos(attack)) > 8.
            && (role != 0 || shot.is_some_and(|(e, _)| e.item == Item::Tnt))
            && (!large || builder || defender || support)
            && (defender || elevated || s.flags[attack] == Flag::Home)
            && (!builder || elevated || matches!(self.sky, Sky::Done))
            && threat.is_none_or(|(_, d)| d > 4.5)
            && let Some((enemy, narrow)) = shot
            && (p.draw > 0 || defender || elevated || narrow || role == 1 || support)
        {
            order.item = Item::Bow;
            order.keys = key::SNEAK;
            order.look(lead(p, enemy, self.volley, s.skill));
            // Archers on a ramp hold their position between draws.
            if !ready {
                return order;
            }
            if p.draw < BOW_CHARGE {
                order.keys |= key::ACTION;
            } else {
                self.volley += 1;
                self.next_arrow = tick
                    + if large {
                        10 + (shift + self.volley * 3) % 8
                    } else if defender {
                        48
                    } else if elevated {
                        68
                    } else if narrow {
                        58
                    } else {
                        100
                    };
            }
            return order;
        }

        if ramp && foot.y > DECK {
            return self.extend_lane(p, w, Item::Brick);
        }

        if builder && let Some(flank) = self.sky_route(p, s, w) {
            return flank;
        }

        if !carrying
            && !defender
            && threat.is_none_or(|(_, d)| d > 4.)
            && let Some(shelter) = self.shelter(p, s, w)
        {
            return shelter;
        }

        let mut goal = s.flag_pos(attack);
        let mut flank = role == 2;
        if defender {
            goal = s.flag_pos(guard) + vec3(-4., 0., 2.) * team.sign() as f32;
            if let Some((e, _)) = threat
                && e.pos.distance(s.flag_pos(guard)) < 12.
            {
                goal = e.pos;
            }
        }
        let return_lane = team.sign() * if s.round.is_multiple_of(2) { 8 } else { -8 };
        if carrying {
            if crowded {
                self.crossing_lane = Some(return_lane);
            }
            goal = s.arena.home(team);
        } else if assignment.is_none()
            && (role == 3
                || (!crowded && role == 2)
                || (large && role == 5)
                || (!crowded && p.pos.distance(s.flag_pos(recover)) < 6.))
            && s.flags[recover] != Flag::Home
        {
            goal = s.flag_pos(recover);
            flank = false;
        } else if !defender && matches!(s.flags[attack], Flag::Held(_)) {
            if crowded && role <= 1 {
                self.crossing_lane = Some(return_lane);
            }
            let lateral = if role.is_multiple_of(2) { 1.5 } else { -1.5 };
            goal =
                s.flag_pos(attack) + vec3(if role < 2 { 3. } else { -2. }, 0., lateral) * team.sign() as f32;
            flank = false;
        } else if large
            && !defender
            && matches!(s.flags[attack], Flag::Home)
            && p.pos.distance(goal) < 7.
            && role == 0
            && phase % 45 < 20
            && !s
                .players
                .iter()
                .any(|a| a.alive() && a.team() == team && a.id != id && a.pos.distance(p.pos) < 5.)
        {
            // Wait for support before running for the flag.
            order.look(goal - p.pos);
            return order;
        }
        if large || s.arena == Arena::Breakwater {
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

    // Aim for the stair landing first so the deck pathfinder doesn't route under the platform.
    fn battery_waypoint(&self, p: &Player, s: &State, targets: &Targets) -> Option<IVec3> {
        let side = p.team().sign();
        let here = cell(p.pos);
        let x = here.x * side;
        if x < s.arena.front() - 3 || (s.arena == Arena::Summit && x > 52) || self.stuck > 60 {
            return None;
        }
        let top = s
            .cannons
            .iter()
            .enumerate()
            .find(|(i, c)| {
                !targets.occupied_by_other(*i, p.id) && c.cell.x.signum() == side && c.cell.z.signum() == side
            })?
            .1
            .cell;
        Some(match s.arena {
            Arena::Caldera if here.y <= DECK + 1 && (x - 45).abs() > 1 => ivec3(45 * side, 9, 12 * side),
            Arena::Caldera if here.y < top.y => ivec3(45 * side, top.y, 23 * side),
            Arena::Spires if here.y < top.y => ivec3(50 * side, top.y, 21 * side),
            Arena::Highlands if x > 55 => ivec3(53 * side, 30, top.z),
            Arena::Highlands if here.y < top.y => ivec3(27 * side, top.y, top.z),
            Arena::Summit if here.y < top.y => ivec3(39 * side, top.y, 16 * side),
            _ => top + IVec3::X * side * 2,
        })
    }

    // Hold the gun through reloads, but release it for other operators or
    // when the lane stays empty. The weapon itself controls ammo and reload.
    fn bombard(&mut self, p: &Player, s: &State, w: &Terrain, targets: &Targets) -> Option<Input> {
        use crate::arsenal::{BARREL_LIFT, MUZZLE_SPEED};
        let elevated = matches!(s.arena, Arena::Caldera | Arena::Spires | Arena::Highlands | Arena::Summit);
        if s.tick < self.next_salvo || p.tnt == 0 || p.wet {
            return None;
        }
        let mut order = Input { item: Item::Tnt, ..Input::facing(p) };
        let Some(index) = s
            .nearby_cannon(p.id, w)
            .filter(|&i| s.arena != Arena::Breakwater || s.cannons[i].cell.x.abs() == 9)
        else {
            if elevated {
                let goal = self.battery_waypoint(p, s, targets)?;
                order.item = Item::Blade;
                self.travel_height_aware(p, w, center(goal), s.tick, &mut order);
                return Some(order);
            }
            // Approach a gun on the current level, never the base of a tower.
            let (_, gun) = s
                .cannons
                .iter()
                .enumerate()
                .filter(|(i, c)| {
                    !targets.occupied_by_other(*i, p.id)
                        && c.cell.x.signum() == p.team().sign()
                        && (s.arena != Arena::Breakwater || c.cell.x.abs() == 9)
                        && (p.pos.y - c.cell.y as f32).abs() <= 0.5
                })
                .min_by_key(|(_, c)| c.cell.distance_squared(cell(p.pos)))?;
            if p.pos.x.signum() != p.team().sign() as f32 || p.pos.distance(center(gun.cell)) >= 24. {
                return None;
            }
            order.item = Item::Blade;
            self.travel(p, w, center(gun.cell) + Vec3::X * p.team().sign() as f32, s.tick, false, &mut order);
            return Some(order);
        };
        let gun = &s.cannons[index];
        if targets.occupied_by_other(index, p.id) || !p.grounded {
            return None;
        }
        if self.salvo.as_ref().is_none_or(|salvo| salvo.mount != index) {
            // Step onto the protected crew deck instead of stopping at the
            // edge of interaction range, where a hit can knock us off the gun.
            let station = center(gun.cell + IVec3::X * gun.cell.x.signum() * 2);
            let approach = (station - p.pos).flat();
            if approach.length() > 0.9
                && movement::supported(w, p.pos + approach.normalize() * 0.6)
                && w.visible(p.eye(), station + Vec3::Y)
            {
                order.look(approach);
                order.keys = key::FORWARD;
                return Some(order);
            }
            // Vary the burst between visits. A full volley also spends any
            // TNT replenished during the sequence.
            let roll = (s.tick / HZ + p.id as u32 + s.round) % 4;
            self.salvo = Some(Salvo {
                mount: index,
                ready: s.tick + HZ,
                abandon: s.tick + 6 * HZ,
                remaining: (roll != 0).then_some(2 + roll as u8),
            });
        }
        let salvo = self.salvo.as_mut()?;
        if s.tick >= salvo.abandon {
            self.next_salvo = s.tick + 6 * HZ;
            return None;
        }
        let origin = cannon_launch(gun).0;
        let range = if elevated { 60. } else { 40. };
        let target = s
            .players
            .iter()
            .filter(|a| a.team() != p.team() && a.alive() && a.pos.distance(origin) < range)
            .filter(|a| w.get(cell(a.pos - Vec3::Y * 0.1)).solid() && w.visible(p.eye(), a.eye()))
            .filter(|a| {
                !s.players.iter().any(|ally| {
                    ally.team() == p.team() && ally.alive() && ally.pos.distance_squared(a.pos) < 36.
                })
            })
            .min_by_key(|a| a.pos.distance_squared(origin) as i32);
        let Some(enemy) = target else {
            // Keep watching the lane while a runner jumps or an ally passes.
            salvo.ready = salvo.ready.max(s.tick + HZ / 3);
            return Some(order);
        };
        let delta = center(cell(enemy.pos - Vec3::Y * 0.1)) - origin;
        order.look(delta);
        // Lead gravity using the same semi-implicit step as projectiles.
        let mut pitch = order.pitch;
        for _ in 0..4 {
            let t = delta.xz_len() / (MUZZLE_SPEED * pitch.cos());
            pitch = (delta.y + 0.5 * CANNON_GRAVITY * t * (t + DT)).atan2(delta.xz_len());
        }
        order.pitch = pitch - BARREL_LIFT;
        // Turn along the short arc rather than snapping across the lane.
        let turn = order.yaw - gun.yaw;
        let yaw = turn.sin().atan2(turn.cos());
        let elevation = order.pitch - gun.pitch;
        order.yaw = gun.yaw + yaw.clamp(-0.12, 0.12);
        order.pitch = gun.pitch + elevation.clamp(-0.06, 0.06);
        if gun.reload == 0 && s.tick >= salvo.ready && yaw.abs() <= 0.12 && elevation.abs() <= 0.06 {
            order.keys = key::ACTION;
            if let Some(left) = &mut salvo.remaining {
                *left -= 1;
            }
            salvo.ready = s.tick + HZ;
            salvo.abandon = s.tick + 5 * HZ;
            if p.tnt == 1 || salvo.remaining == Some(0) {
                self.next_salvo = s.tick + 20 * HZ;
                self.salvo = None;
            }
        }
        Some(order)
    }

    fn track_progress(&mut self, p: &Player) {
        if (p.pos - self.last_pos).xz_len() < 0.024 {
            self.stuck = self.stuck.saturating_add(1);
        } else {
            self.stuck = 0;
        }
        self.last_pos = p.pos;
    }

    fn extend_lane(&mut self, p: &Player, w: &Terrain, item: Item) -> Input {
        self.track_progress(p);
        let mut order = Input::facing(p);
        let forward = -IVec3::X * p.team().sign();
        order.look(forward.as_vec3() - Vec3::Y);
        order.keys = key::SNEAK | key::FORWARD;
        let foot = cell(p.pos - Vec3::Y * 0.05);
        let next = foot + forward;
        if !w.get(next).solid() && !w.get(next + IVec3::Y).solid() {
            order.item = item;
            order.keys |= key::ACTION;
            if item == Item::Stair && p.pack.stairs == 0 {
                order.craft = Some(Recipe::Stairs);
            }
        }
        order
    }

    fn travel(&mut self, p: &Player, w: &Terrain, target: Vec3, tick: u32, flank: bool, out: &mut Input) {
        if w.arena.imported() {
            return self.travel_height_aware(p, w, target, tick, out);
        }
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
            let lane = self.crossing_lane.unwrap_or_else(|| crossing_lane(p));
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
        self.track_progress(p);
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
                out.keys = key::ACTION;
                out.item = Item::Axe;
            }
        } else if p.grounded && p.pos.y < DECK as f32 + 0.9 {
            out.keys |= key::JUMP;
            if p.pos.y < DECK as f32 - 0.1 && p.bricks > 0 {
                out.pitch = -1.56;
                out.item = Item::Brick;
                out.keys = key::ACTION | key::JUMP;
            }
        } else if !w.get(floor).solid() && p.grounded && foot.y == DECK && !w.get(floor - IVec3::Y).solid() {
            out.item = Item::Brick;
            out.keys = key::SNEAK | key::ACTION | key::FORWARD;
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
    let inside = |p: IVec3| p.x.abs() < HALF_X && p.z.abs() < HALF_Z;
    if !inside(start) || !inside(goal) {
        return vec![];
    }
    let mut cost = vec![u16::MAX; N];
    const { assert!(N < u16::MAX as usize) };
    let mut parent = vec![u16::MAX; N];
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
                j = parent[j] as usize;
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
            // Every move costs at least ten. Skip terrain reads when even
            // an empty, supported tile cannot improve the existing route.
            let to = index(n);
            if g + 10 >= cost[to] {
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
            if g + weight < cost[to] {
                cost[to] = g + weight;
                parent[to] = i as u16;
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
    fn target_lists_refresh_between_ticks_and_preserve_tie_order() {
        let mut game = Game::new();
        let mut targets = Targets::default();
        targets.refresh(&game.state, &game.terrain);
        game.state.players[1].hp = 0;
        game.state.players[3].cooldown = 1;
        game.state.flags[0] = Flag::Held(3);
        targets.refresh(&game.state, &game.terrain);
        let enemies = &targets.teams[Team::of(1) as usize];
        assert_eq!(enemies[0].id, 3);
        assert!(enemies[0].carrying && enemies[0].loud);
        assert!(enemies.windows(2).all(|pair| pair[0].id < pair[1].id));
    }

    #[test]
    fn gunner_yields_mid_aim_and_must_aim_again_after_a_human_leaves() {
        let mut game = Game::new();
        let s = &mut game.state;
        let w = &game.terrain;
        let mut brain = Brain::default();
        let (ally, enemy, id) = (0, 1, 2);
        s.tick = HZ * 18;
        s.players[id].pos = center(s.cannons[1].cell) - vec3(2., 0.5, 0.);
        s.players[id].grounded = true;
        s.players[enemy].pos = vec3(0.5, 9., 0.5);
        s.players[ally].bot = false;
        s.players[ally].item = Item::Blade;
        let other_gun = center(s.cannons[0].cell) + vec3(2., -0.5, 0.);
        s.players[ally].pos = other_gun;
        assert_eq!(s.nearby_cannon(ally, w), Some(0));
        // Feed the turret movement back into planning as the simulation does.
        for _ in 0..HZ {
            let input = brain.think(id, s, w);
            assert_eq!(input.item, Item::Tnt);
            assert!(!input.held(key::ACTION));
            s.cannons[1].yaw = input.yaw;
            s.cannons[1].pitch = input.pitch;
            s.tick += 1;
        }
        assert!(brain.clone().think(id, s, w).held(key::ACTION));

        s.players[ally].pos = s.players[id].pos;
        assert_eq!(s.nearby_cannon(ally, w), Some(1));
        assert_ne!(brain.think(id, s, w).item, Item::Tnt);

        s.players[ally].pos = other_gun;
        s.tick += 1;
        let retry = brain.think(id, s, w);
        assert_eq!(retry.item, Item::Tnt);
        assert!(!retry.held(key::ACTION));
        s.tick += HZ;
        assert!(brain.think(id, s, w).held(key::ACTION));
    }

    #[test]
    fn gunners_share_one_claim_and_yield_to_an_existing_bot_operator() {
        let mut game = Game::new();
        let s = &mut game.state;
        let w = &game.terrain;
        let mut targets = Targets::default();
        s.tick = HZ * 18;
        let position = center(s.cannons[1].cell) - vec3(2., 0.5, 0.);
        for id in [2, 3] {
            s.players[id].pos = position;
            s.players[id].grounded = true;
        }
        targets.refresh(s, w);
        assert!(!targets.occupied_by_other(1, 2));
        assert!(targets.occupied_by_other(1, 3));

        s.players[3].item = Item::Tnt;
        targets.refresh(s, w);
        assert!(targets.occupied_by_other(1, 2));
        assert!(!targets.occupied_by_other(1, 3));

        // A teammate already operating the gun also takes precedence over the assigned gunner.
        s.players[3].pos = s.arena.spawn(3);
        s.players[1].pos = vec3(0.5, 9., 0.5);
        s.players[4].pos = position;
        s.players[4].item = Item::Tnt;
        let mut brain = Brain::default();
        assert_ne!(brain.think(2, s, w).item, Item::Tnt);
        s.players[4].item = Item::Blade;
        assert_eq!(brain.think(2, s, w).item, Item::Tnt);
    }

    #[test]
    fn archers_lead_runners_but_vary_their_aim_between_shots() {
        let mut game = Game::new();
        let (p, others) = game.state.players.split_first_mut().unwrap();
        let enemy = &mut others[0];
        enemy.pos = p.pos + Vec3::X * 24.;
        enemy.vel = Vec3::Z * 6.;
        let first = lead(p, enemy, 0, BotSkill::Normal);
        assert!(first.z > 2. && first.y > 0.);
        assert_ne!(first, lead(p, enemy, 1, BotSkill::Normal));
        enemy.vel = -enemy.vel;
        assert!(lead(p, enemy, 0, BotSkill::Normal).z < -2.);
    }

    #[test]
    fn sniper_prefers_an_exposed_bridge_runner_over_a_closer_target() {
        let mut game = Game::new();
        game.state.players.truncate(4);
        for (i, pos) in
            [ivec3(-35, 20, 0), ivec3(0, 20, 12), ivec3(0, 20, 0), ivec3(22, 20, 0)].into_iter().enumerate()
        {
            game.state.players[i].pos = center(pos) + Vec3::Y * 0.5;
            game.terrain.set(pos, Block::Stone);
            if i == 1 {
                game.terrain.set(pos + IVec3::X, Block::Stone);
                game.terrain.set(pos + IVec3::Z, Block::Stone);
            }
        }
        let mut brain = Brain { age: 200, ..Default::default() };
        let cmd = brain.think(2, &game.state, &game.terrain);
        assert_eq!(cmd.item, Item::Bow);
        assert!(cmd.held(key::ACTION) && cmd.held(key::SNEAK));
        assert!(cmd.yaw.abs() < 0.1);
    }

    #[test]
    fn runners_brake_before_crossing_live_fire() {
        let mut game = Game::new();
        let s = &mut game.state;
        s.players[0].pos = vec3(0.5, 9., -0.5);
        s.players[0].grounded = true;
        let walk = Input { yaw: std::f32::consts::FRAC_PI_2, keys: key::FORWARD, ..Input::default() };
        for kind in [ShotKind::Arrow, ShotKind::Shell] {
            s.shots = vec![Shot {
                id: 1,
                owner: 1,
                kind,
                pos: vec3(-5.5, 10.5, 0.5),
                vel: Vec3::X * 30.,
                fuse: 60,
            }];
            let mut cmd = walk;
            Brain::avoid_fire(&s.players[0], s, &game.terrain, &mut cmd);
            assert!(!cmd.held(key::FORWARD));
            s.shots[0].vel = -s.shots[0].vel;
            cmd = walk;
            Brain::avoid_fire(&s.players[0], s, &game.terrain, &mut cmd);
            assert!(cmd.held(key::FORWARD));
        }
        s.shots.clear();
        let ally = &mut s.players[2];
        ally.pos = vec3(-4.5, 9., 0.5);
        ally.yaw = 0.;
        ally.pitch = 0.;
        ally.item = Item::Bow;
        ally.draw = 10;
        let mut cmd = walk;
        Brain::avoid_fire(&s.players[0], s, &game.terrain, &mut cmd);
        assert!(!cmd.held(key::FORWARD));
    }

    #[test]
    fn high_builder_switches_to_stairs_when_an_arrow_approaches() {
        let mut game = Game::on_map(Arena::Crags);
        let id = 4;
        let p = &mut game.state.players[id];
        p.pos = vec3(-2.5, 20., 2.5);
        game.terrain.set(ivec3(-3, 19, 2), Block::Tide);
        game.state.shots.push(Shot {
            id: 1,
            owner: 1,
            kind: ShotKind::Arrow,
            pos: p.eye() + Vec3::X * 12.,
            vel: Vec3::NEG_X * 40.,
            fuse: 60,
        });
        let mut brain = Brain { age: 400, sky: Sky::Cross, ..Default::default() };
        let cmd = brain.think(id, &game.state, &game.terrain);
        assert_eq!(cmd.item, Item::Stair);
        assert_eq!(cmd.craft, Some(Recipe::Stairs));
        assert!(cmd.held(key::ACTION));
    }

    #[test]
    fn skill_changes_accuracy_and_mistakes_can_carry_a_bot_off_a_bridge() {
        let mut game = Game::on_map(Arena::Crags).with_skill(BotSkill::Easy);
        game.state.players.truncate(2);
        let p = &mut game.state.players[0];
        p.pos = vec3(0.5, 9., 0.5);
        p.vel = Vec3::X * 6.;
        p.yaw = 0.;
        for x in -12..=12 {
            game.terrain.set(ivec3(x, 8, 0), Block::Tide);
        }
        let p = &game.state.players[0];
        let e = &game.state.players[1];
        let target = e.pos + Vec3::Y * 1.1 - p.eye();
        let miss = |skill| lead(p, e, 1, skill).flat().normalize().distance(target.flat().normalize());
        assert!(miss(BotSkill::Hard) < miss(BotSkill::Normal));
        assert!(miss(BotSkill::Normal) < miss(BotSkill::Easy));
        for tick in 1..10000 {
            let mut brain = Brain::default();
            game.state.tick = tick;
            let order = brain.think(0, &game.state, &game.terrain);
            if brain.misstep > 0 {
                let mut walker = game.state.players[0].clone();
                movement::advance(&mut walker, &game.terrain, order, false);
                for _ in 0..10 {
                    let order = brain.think(0, &game.state, &game.terrain);
                    movement::advance(&mut walker, &game.terrain, order, false);
                }
                assert!(!walker.grounded && walker.pos.y < 9.);
                return;
            }
        }
        panic!("no misstep on an exposed bridge");
    }

    #[test]
    fn archer_climbs_above_a_distant_rival_then_holds_position_to_fire() {
        let mut game = Game::on_map(Arena::Caldera);
        game.state.players.truncate(3);
        let id = 2;
        let z = crossing_lane(&game.state.players[id]);
        game.state.players[1].pos = vec3(26.5, 19., z as f32 + 0.5);
        let mut brain = Brain { age: 300, ..Default::default() };
        for (x, y) in [(-27, 15), (-20, 22)] {
            let at = ivec3(x, y, z);
            game.terrain.set(at, Block::Tide);
            game.state.players[id].pos = center(at) + Vec3::Y * 0.5;
            let order = brain.think(id, &game.state, &game.terrain);
            if y == 15 {
                assert_eq!(order.item, Item::Stair);
                assert_eq!(order.craft, Some(Recipe::Stairs));
                assert!(order.held(key::ACTION));
            } else {
                assert_eq!(order.item, Item::Bow);
                assert!(order.held(key::ACTION));
                game.state.players[id].cooldown = 5;
                let hold = brain.think(id, &game.state, &game.terrain);
                assert_eq!(hold.item, Item::Bow);
                assert_eq!(hold.keys, key::SNEAK);
            }
        }
    }

    #[test]
    fn squads_cover_narrow_mountain_crossings_with_elevated_volleys() {
        let arena = Arena::Crags;
        let mut game = Game::on_map(arena);
        let mut archers = std::collections::BTreeSet::new();
        let mut peak = 0;
        for _ in 0..15 * HZ {
            game.step();
            for event in game.take_events() {
                if event.kind == Effect::Arrow && event.pos.y > DECK as f32 + 5. {
                    archers.insert(event.actor);
                }
            }
            peak = peak.max(game.state.shots.iter().filter(|s| s.kind == ShotKind::Arrow).count());
        }
        assert!(peak >= 6, "only {peak} simultaneous arrows");
        for team in Team::ALL {
            assert!(archers.iter().filter(|&&id| Team::of(id) == team).count() >= 2);
            let x = team.sign() * (arena.front() - 3);
            let lanes = (-12..=12).filter(|&z| game.terrain.get(ivec3(x, DECK, z)) == team.block()).count();
            assert_eq!(lanes, 2, "{team:?} should share two low routes");
        }
    }
}
