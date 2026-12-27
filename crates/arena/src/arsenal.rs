use crate::{
    world::{Block, Edit, Facing, Flow, Hit, REACH, Terrain, cell, center},
    *,
};
use glam::{IVec3, Vec3, ivec3};
use std::collections::VecDeque;

pub const CANNON_GRAVITY: f32 = 14.;
pub(crate) const MUZZLE_SPEED: f32 = 30.;
pub(crate) const BARREL_LIFT: f32 = 0.19;
const RELOAD: u16 = 48;
const ARROW_BASE_SPEED: f32 = 16.;
const ARROW_DRAW_BONUS: f32 = 25.;

pub fn targeting(p: &Player, w: &Terrain) -> Option<Hit> {
    let mut hit = w.pick(p.eye(), p.dir(), REACH, p.item == Item::Bucket && p.refill > 0)?;
    // The entire marked bedrock square can be aimed at to disarm its small button.
    if matches!(p.item, Item::Axe | Item::Brick)
        && w.get(hit.voxel) == Block::Bedrock
        && w.get(hit.outside()) == Block::Button
    {
        hit.voxel = hit.outside();
    }
    Some(hit)
}

/// A moving or crouched builder can reach one cell beyond the leading edge. Stairs join
/// the high corner of the current step, bricks continue the horizontal deck.
pub fn placement(p: &Player, w: &Terrain) -> Option<IVec3> {
    placement_for(p, w, p.vel.flat().dot(p.dir().flat()) > 0.1)
}

fn placement_for(p: &Player, w: &Terrain, forward: bool) -> Option<IVec3> {
    if matches!(p.item, Item::Brick | Item::Stair)
        && p.grounded
        && ((p.sneaking && p.pitch < -0.36) || (p.pitch < 0.35 && forward))
    {
        let ahead = Facing::from_dir(p.dir()).dir();
        let foot = cell(p.pos - Vec3::Y * 0.05);
        let edge = if w.get(foot).solid() { foot + ahead } else { foot };
        if !w.get(edge - ahead).solid() {
            return None;
        }
        let target = if p.item == Item::Stair { edge + IVec3::Y } else { edge };
        if !w.get(target).solid() && w.visible(p.eye(), center(target) + Vec3::Y * 0.49) {
            return Some(target);
        }
        return None;
    }
    let hit = targeting(p, w)?;
    match w.get(hit.voxel) {
        Block::Water | Block::Button => Some(hit.voxel),
        Block::Ladder(d) if p.item == Item::Ladder => {
            let mut at = hit.voxel + IVec3::Y;
            while w.get(at) == Block::Ladder(d) {
                at += IVec3::Y;
            }
            let point = center(at) + d.dir().as_vec3() * 0.4;
            (point.distance(p.eye()) <= REACH && w.visible(p.eye(), point)).then_some(at)
        }
        Block::Ladder(_) => Some(hit.voxel),
        _ => Some(hit.outside()),
    }
}

pub fn construction(p: &Player, w: &Terrain, at: IVec3) -> Option<Block> {
    Some(match p.item {
        Item::Stair => Block::Stair(Facing::from_dir(p.dir())),
        Item::Ladder => Block::Ladder(ladder_wall(p, w, at)?),
        Item::Button => Block::Button,
        Item::Brick => p.team().block(),
        _ => return None,
    })
}

fn ladder_wall(p: &Player, w: &Terrain, at: IVec3) -> Option<Facing> {
    let dir = match w.get(at - IVec3::Y) {
        Block::Ladder(d) if w.get(at + d.dir()).full() => d,
        _ => {
            let h = targeting(p, w)?;
            if h.face.y != 0 || h.face == IVec3::ZERO || h.outside() != at {
                return None;
            }
            Facing::from_dir(-h.face.as_vec3())
        }
    };
    w.get(at + dir.dir()).full().then_some(dir)
}

pub fn cannon_launch(c: &Cannon) -> (Vec3, Vec3) {
    let dir = direction(c.yaw, (c.pitch + BARREL_LIFT).clamp(-0.4, 1.15));
    let origin = center(c.cell) + Vec3::Y * 0.59;
    (origin, dir * MUZZLE_SPEED)
}

// Prefer the closest downhill route within four cells. Equal costs split the flow.
fn drop_distance(at: IVec3, previous: IVec3, remaining: u8, open: &impl Fn(IVec3) -> bool) -> u8 {
    if !open(at) {
        return u8::MAX;
    }
    if open(at - IVec3::Y) {
        return 0;
    }
    if remaining == 0 {
        return u8::MAX;
    }
    Facing::ALL
        .into_iter()
        .map(|f| at + f.dir())
        .filter(|&p| p != previous)
        .map(|p| drop_distance(p, at, remaining - 1, open).saturating_add(1))
        .min()
        .unwrap()
}

impl Game {
    pub(crate) fn act(&mut self, id: usize, order: Input) {
        let use_item = order.held(key::USE);
        let attack = order.held(key::ATTACK);
        let p = &mut self.state.players[id];
        if p.item != Item::Bow {
            p.draw = 0;
        }
        if !attack || p.guarding || !matches!(p.item, Item::Axe | Item::Brick) {
            p.mining = None;
            p.progress = 0;
        }
        if p.guarding {
            return;
        }
        if attack || use_item {
            p.immunity = 0;
        }
        if p.item == Item::Bow {
            if attack && p.cooldown == 0 {
                p.draw = (p.draw + 1).min(BOW_CHARGE);
            } else if p.draw > 0 {
                let speed = ARROW_BASE_SPEED + (p.draw as f32 / BOW_CHARGE as f32) * ARROW_DRAW_BONUS;
                let (pos, vel) = (p.eye(), p.dir() * speed);
                p.cooldown = 9;
                p.draw = 0;
                self.shoot(id, ShotKind::Arrow, pos, vel, 72);
                self.emit(Effect::Arrow, pos, id, None);
            }
            return;
        }
        if p.item == Item::Tnt
            && let Some(index) = self.state.nearby_cannon(id, &self.terrain)
        {
            let p = &mut self.state.players[id];
            let c = &mut self.state.cannons[index];
            c.yaw = p.yaw;
            c.pitch = p.pitch;
            if attack && c.reload == 0 && p.tnt > 0 {
                p.tnt -= 1;
                c.reload = RELOAD;
                let (pos, vel) = cannon_launch(c);
                self.shoot(id, ShotKind::Shell, pos, vel, 126);
                self.emit(Effect::Launch, pos, id, None);
                return;
            }
        }
        let p = &self.state.players[id];
        if attack && p.cooldown == 0 && matches!(p.item, Item::Blade | Item::Axe | Item::Brick) {
            let hit = targeting(p, &self.terrain);
            let reach = hit.map_or(3.55, |h| h.distance.min(3.55));
            let enemy = self.opponent(id, p.eye(), p.dir(), reach, 0.17);
            if p.item == Item::Blade || (p.item == Item::Axe && enemy.is_some()) {
                self.swing(id, enemy, order.held(key::SPRINT));
            } else if let Some(hit) = hit {
                self.mine(id, hit.voxel);
            } else {
                let player = &mut self.state.players[id];
                player.mining = None;
                player.progress = 0;
            }
        }
        let p = &self.state.players[id];
        if !use_item
            || p.use_delay > 0
            || (self.using[id] && !matches!(p.item, Item::Brick | Item::Stair | Item::Ladder | Item::Button))
        {
            return;
        }
        if let Some(at) = placement_for(p, &self.terrain, order.held(key::FORWARD)) {
            self.place(id, at);
        }
    }

    fn opponent(&self, id: usize, origin: Vec3, dir: Vec3, range: f32, margin: f32) -> Option<usize> {
        self.state
            .players
            .iter()
            .filter(|p| p.alive() && p.team() != Team::of(id))
            .filter_map(|p| movement::body_hit(origin, dir, range, p.pos, margin).map(|d| (p.id, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    fn swing(&mut self, id: usize, enemy: Option<usize>, sprint: bool) {
        let p = &mut self.state.players[id];
        let axe = p.item == Item::Axe;
        let strength = p.melee_damage();
        let dive = p.dive > 0;
        let critical = (p.vel.y < -1. && !p.wet) || dive;
        p.dive = 0;
        let running = sprint && p.vel.xz_len() > 5.4;
        let origin = p.eye();
        p.cooldown = if axe { 24 } else { 14 };
        p.mining = None;
        p.progress = 0;
        self.emit(Effect::Swing, origin, id, enemy);
        let Some(target) = enemy else {
            return;
        };
        let victim = &self.state.players[target];
        let before = victim.hp;
        let pos = victim.pos + Vec3::Y;
        let dir = (pos - origin).flat().normalize_or_zero();
        let blocked = self.blocked(target, dir, axe);
        if blocked && !axe {
            return;
        }
        let damage = if blocked { 12 } else { strength };
        let impulse = dir * if running { 9. } else { 6. } + Vec3::Y * 4.7;
        self.damage(
            target,
            if critical { damage * 3 / 2 } else { damage },
            impulse,
            Some(id),
            if axe { DamageSource::Axe } else { DamageSource::Blade },
        );
        let lost = before - self.state.players[target].hp;
        if dive && lost > 0 {
            self.emit(Effect::DiveHit(lost as u8), pos, id, Some(target));
        }
    }

    fn blocked(&mut self, target: usize, travel: Vec3, axe: bool) -> bool {
        let p = &mut self.state.players[target];
        if !p.guarding || direction(p.yaw, 0.).dot(travel) > -0.23 {
            return false;
        }
        if axe {
            p.shield_lock = 75;
            p.guarding = false;
        }
        let pos = p.eye();
        self.emit(if axe { Effect::Shatter } else { Effect::Parry }, pos, target, None);
        true
    }

    /// The socket reinforces a friendly replacement brick. The original diamond
    /// seal is still stronger, and ordinary bridges keep their normal break time.
    pub fn mining_ticks(&self, at: IVec3) -> u16 {
        let block = self.terrain.get(at);
        if self.state.mode == Mode::Core
            && !block.seal()
            && let Some(team) = block.team()
            && self.state.arena.vents(team).contains(&at)
        {
            return Block::Stone.mining_ticks();
        }
        block.mining_ticks()
    }

    fn mine(&mut self, id: usize, at: IVec3) {
        let ticks = self.mining_ticks(at);
        let b = self.terrain.get(at);
        let p = &mut self.state.players[id];
        if !b.breakable() || (b.seal() && b.team() == Some(p.team())) || !self.terrain.can_build(at) {
            p.mining = None;
            p.progress = 0;
            return;
        }
        if p.mining != Some(at) {
            p.mining = Some(at);
            p.progress = 0;
        }
        p.progress += p.mining_speed();
        if p.progress >= ticks * 2 {
            p.mining = None;
            p.progress = 0;
            let pack = &mut p.pack;
            let mut effect = Effect::Mine;
            match b {
                Block::Iron => {
                    let before = pack.iron;
                    pack.iron = (before + crafting::IRON_YIELD).min(crafting::MAX_IRON);
                    if pack.iron > before {
                        effect = Effect::Iron;
                    }
                }
                Block::Button => pack.buttons = (pack.buttons + 1).min(crafting::STACK),
                Block::Ladder(_) => pack.ladders = (pack.ladders + 1).min(crafting::STACK),
                Block::Stair(_) => pack.stairs = (pack.stairs + 1).min(crafting::STACK),
                _ => p.bricks = (p.bricks + 1).min(MAX_BRICKS),
            }
            p.cooldown = 2;
            self.remove(at, id);
            self.emit(effect, center(at), id, None);
        }
    }

    fn remove(&mut self, at: IVec3, actor: usize) {
        if self.state.mode == Mode::Core && self.terrain.get(at).solid() {
            let enemy = Team::of(actor).other();
            if let Some(index) = self.state.arena.vents(enemy).iter().position(|v| *v == at) {
                self.breach_by[enemy as usize][index] = Some(actor);
            }
        }
        if self.terrain.get(at) == Block::Iron {
            self.iron_respawns.push((at, self.state.tick + HZ * 30));
        }
        for d in Facing::ALL {
            let ladder = at - d.dir();
            if self.terrain.get(ladder) == Block::Ladder(d) {
                self.terrain.set(ladder, Block::Air);
            }
        }
        self.terrain.set(at, Block::Air);
        self.water_dirty = true;
    }

    /// Shared by the build preview and the authority. Item timing is checked separately.
    pub fn can_place(&self, p: &Player, at: IVec3) -> bool {
        if !self.terrain.can_build(at) || !self.terrain.get(at).replaceable() {
            return false;
        }
        if matches!(p.item, Item::Brick | Item::Stair | Item::Ladder)
            && self.terrain.get(at - IVec3::Y) == Block::Button
        {
            return false;
        }
        // Attachments or partial blocks must never plug a vent or prevent a repair.
        if self.state.mode == Mode::Core
            && matches!(p.item, Item::Ladder | Item::Stair)
            && Team::ALL.iter().any(|&t| self.state.arena.vents(t).contains(&at))
        {
            return false;
        }
        if self.state.mode == Mode::Flag
            && Team::ALL.iter().any(|&t| {
                let offset = at - self.state.arena.objective(t);
                offset.x == 0 && offset.z == 0 && offset.y.abs() <= 1
            })
        {
            return false;
        }
        if matches!(p.item, Item::Brick | Item::Stair)
            && self.state.players.iter().any(|other| other.alive() && movement::intersects(other.pos, at))
        {
            return false;
        }
        match p.item {
            Item::Brick => p.bricks > 0,
            Item::Stair => p.pack.stairs > 0,
            Item::Ladder => p.pack.ladders > 0 && ladder_wall(p, &self.terrain, at).is_some(),
            Item::Button => p.pack.buttons > 0 && self.terrain.get(at - IVec3::Y) == Block::Bedrock,
            Item::Bucket => (p.refill > 0) == (self.terrain.get(at) == Block::Water),
            Item::Tnt => {
                p.tnt > 0
                    && !self.state.shots.iter().any(|s| s.kind == ShotKind::Tnt && cell(s.pos) == at)
                    && self.state.shots.iter().filter(|s| s.owner == p.id && s.kind == ShotKind::Tnt).count()
                        < MAX_TNT as usize
            }
            _ => false,
        }
    }

    fn place(&mut self, id: usize, at: IVec3) {
        if !self.can_place(&self.state.players[id], at) {
            return;
        }
        let mut effect = Effect::Place;
        let p = &mut self.state.players[id];
        match p.item {
            Item::Brick | Item::Stair | Item::Ladder | Item::Button => {
                let Some(block) = construction(p, &self.terrain, at) else { return };
                match p.item {
                    Item::Stair => p.pack.stairs -= 1,
                    Item::Ladder => p.pack.ladders -= 1,
                    Item::Button => p.pack.buttons -= 1,
                    _ => p.bricks -= 1,
                }
                if self.state.mode == Mode::Core
                    && block.solid()
                    && self.state.arena.vents(p.team()).contains(&at)
                {
                    p.repairs += 1;
                }
                self.terrain.set(at, block);
                self.sources.retain(|(source, _)| *source != at);
                self.water_dirty = true;
                p.use_delay = 4;
            }
            Item::Bucket if p.refill == 0 => {
                self.sources.push((at, self.state.tick + HZ * 14));
                p.refill = BUCKET_REFILL;
                p.use_delay = 5;
                self.water_dirty = true;
                effect = Effect::Pour;
            }
            Item::Bucket => {
                if let Some(i) = self.sources.iter().position(|(source, _)| *source == at) {
                    self.sources.swap_remove(i);
                    self.water_dirty = true;
                } else if self.flowing.contains(&at.to_array()) {
                    // A placed source is recoverable, its downstream splash is not.
                    return;
                }
                p.refill = 0;
                p.use_delay = 5;
                effect = Effect::Pour;
            }
            Item::Tnt => {
                p.tnt -= 1;
                p.use_delay = 8;
                let fuse = if self.terrain.get(at) == Block::Water { 36 } else { 75 };
                self.shoot(id, ShotKind::Tnt, center(at), Vec3::ZERO, fuse);
                effect = Effect::Fuse;
            }
            _ => return,
        }
        self.emit(effect, center(at), id, None);
    }

    /// Replan only after a terrain change. Advance one visible wave every five ticks.
    pub(crate) fn water_tick(&mut self) {
        let tick = self.state.tick;
        if self.water_dirty || self.sources.iter().any(|(_, until)| *until <= tick) {
            self.water_dirty = false;
            self.sources.retain(|(_, until)| *until > tick);
            let mut queue = VecDeque::new();
            for &(at, _) in &self.sources {
                queue.push_back((at, 0u8, 0usize));
            }
            let mut visited = std::collections::BTreeMap::new();
            let mut waves = VecDeque::new();
            let open = |at: IVec3| {
                self.terrain.contains_cell(at)
                    && (self.terrain.get(at) == Block::Air
                        || (self.terrain.get(at) == Block::Water && self.flowing.contains(&at.to_array())))
            };
            while let Some((at, level, depth)) = queue.pop_front() {
                let key = at.to_array();
                if !open(at) || visited.get(&key).is_some_and(|&(old, _)| old <= level) {
                    continue;
                }
                // A shorter horizontal run can arrive later. Preserve the first arrival time.
                visited.entry(key).or_insert((level, depth)).0 = level;
                let down = at - IVec3::Y;
                if open(down) {
                    queue.push_back((down, 0, depth + 1));
                } else if level < 7 && self.terrain.get(down).solid() {
                    let directions = Facing::ALL.map(|face| {
                        let n = at + face.dir();
                        (n, drop_distance(n, at, 3, &open))
                    });
                    let best = directions.iter().map(|d| d.1).min().unwrap();
                    for (n, cost) in directions {
                        if cost == best && open(n) {
                            queue.push_back((n, level + 1, depth + 1));
                        }
                    }
                }
            }
            self.flowing.retain(|key| {
                if visited.contains_key(key) {
                    return true;
                }
                let at = IVec3::from_array(*key);
                if self.terrain.get(at) == Block::Water {
                    self.terrain.set(at, Block::Air);
                }
                false
            });
            for (key, (level, depth)) in visited {
                let flow = if depth == 0 { Flow::Source } else { Flow::Stream(level) };
                let edit = Edit(IVec3::from_array(key), Block::Water, Some(flow));
                if self.flowing.contains(&key) {
                    // Rerouting can change the height of already wet cells.
                    self.terrain.apply(edit);
                } else {
                    while waves.len() <= depth {
                        waves.push_back(Vec::new());
                    }
                    waves[depth].push(edit);
                }
            }
            self.water_fronts = waves;
            // The source itself must arrest a fall in the placement tick.
            self.advance_water();
            self.advance_water();
            while self.water_fronts.front().is_some_and(Vec::is_empty) {
                self.water_fronts.pop_front();
            }
        }
        if tick.is_multiple_of(5) {
            self.advance_water();
        }
    }

    fn advance_water(&mut self) {
        if let Some(front) = self.water_fronts.pop_front() {
            for edit in front {
                let at = edit.0;
                if self.terrain.get(at) == Block::Air {
                    self.terrain.apply(edit);
                    self.flowing.insert(at.to_array());
                }
            }
        }
    }

    fn shoot(&mut self, owner: usize, kind: ShotKind, pos: Vec3, vel: Vec3, fuse: u16) {
        self.state.shots.push(Shot { id: self.next_shot, owner, kind, pos, vel, fuse });
        self.next_shot += 1;
    }

    pub(crate) fn projectiles(&mut self) {
        for c in &mut self.state.cannons {
            c.reload = c.reload.saturating_sub(1);
        }
        let mut blasts = Vec::new();
        for mut shot in std::mem::take(&mut self.state.shots) {
            shot.fuse = shot.fuse.saturating_sub(1);
            if shot.kind == ShotKind::Embedded {
                let solid = self.terrain.get(cell(shot.pos)).solid();
                if shot.fuse > 0 && solid {
                    self.state.shots.push(shot);
                }
                continue;
            }
            let arrow = shot.kind == ShotKind::Arrow;
            let loose = shot.kind == ShotKind::Tnt;
            let gravity = if arrow {
                12.
            } else if loose {
                22.
            } else {
                CANNON_GRAVITY
            };
            shot.vel.y -= gravity * DT;
            let dir = shot.vel.normalize_or_zero();
            let range = shot.vel.length() * DT;
            let hit = self.terrain.trace(shot.pos, dir, range, false);
            let travel = hit.map_or(range, |h| h.distance);
            if !loose && let Some(target) = self.opponent(shot.owner, shot.pos, dir, travel, 0.09) {
                if arrow {
                    if !self.blocked(target, dir, false) {
                        let amount = (shot.vel.length() * 0.79).round() as i16;
                        // Use impact speed so a quick tap cannot shove like a full draw.
                        let power = ((shot.vel.length() - ARROW_BASE_SPEED) / ARROW_DRAW_BONUS).clamp(0., 1.);
                        let push = dir.flat() * (3.5 + 3. * power) + Vec3::Y * (2. + 1.6 * power);
                        self.damage(target, amount, push, Some(shot.owner), DamageSource::Arrow);
                    }
                } else {
                    blasts.push((shot.pos, shot.owner, shot.kind));
                }
                continue;
            }

            shot.pos += dir * (travel - if hit.is_some() { 0.025 } else { 0. }).max(0.);
            if shot.pos.y < -2. {
                continue;
            }
            if let Some(hit) = hit {
                if loose {
                    shot.vel *= Vec3::ONE - hit.face.abs().as_vec3();
                    shot.vel *= 0.76;
                } else if arrow {
                    self.emit(Effect::Impact, shot.pos, shot.owner, None);
                    shot.kind = ShotKind::Embedded;
                    shot.pos += dir * 0.04;
                    shot.vel = dir;
                    shot.fuse = (HZ * 60) as u16;
                    self.state.shots.push(shot);
                    continue;
                } else {
                    shot.fuse = 0;
                }
            }
            if shot.fuse == 0 {
                if !arrow {
                    blasts.push((shot.pos, shot.owner, shot.kind));
                }
            } else {
                self.state.shots.push(shot);
            }
        }
        for (pos, owner, kind) in blasts {
            self.blast(pos, owner, kind);
        }
    }

    fn blast(&mut self, pos: Vec3, owner: usize, kind: ShotKind) {
        let origin = cell(pos);
        let wet = self.terrain.get(origin) == Block::Water;
        self.emit(if wet { Effect::Foam } else { Effect::Blast }, pos, owner, None);
        // A water charge preserves the barrel. Loose TNT ahead of it becomes the projectile.
        for shot in &mut self.state.shots {
            if shot.kind != ShotKind::Tnt {
                continue;
            }
            let d = shot.pos - pos;
            if d.length() < 4.5 {
                if wet {
                    shot.vel += d.flat().normalize_or_zero() * 24. + Vec3::Y * 10.;
                } else {
                    shot.vel += d.normalize_or_zero() * 8. + Vec3::Y * 6.;
                    shot.fuse = shot.fuse.min(11);
                }
            }
        }
        for i in 0..self.state.players.len() {
            if i != owner && Team::of(i) == Team::of(owner) {
                continue;
            }
            let p = &self.state.players[i];
            let d = p.pos + Vec3::Y - pos;
            let exposure = if self.terrain.visible(pos, p.eye()) { 1. } else { 0.32 };
            let scale = (1. - d.length() / 6.8).max(0.) * exposure * if wet { 0.35 } else { 1. };
            if scale <= 0.01 {
                continue;
            }
            let impulse = (d.normalize_or_zero() * 16. + Vec3::Y * 9.) * scale;
            self.damage(
                i,
                (100. * scale).ceil() as i16,
                impulse,
                Some(owner),
                if kind == ShotKind::Shell { DamageSource::Cannon } else { DamageSource::Tnt },
            );
        }
        if wet {
            return;
        }
        for x in -3..=3 {
            for y in -3..=3 {
                for z in -3..=3 {
                    let at = origin + ivec3(x, y, z);
                    let b = self.terrain.get(at);
                    if !b.breakable()
                        || !self.terrain.can_build(at)
                        || (b.seal() && b.team() == Some(Team::of(owner)))
                    {
                        continue;
                    }
                    let radius = if b.seal() {
                        1.55
                    } else if matches!(b, Block::Stone | Block::Copper) {
                        2.25
                    } else {
                        3.2
                    };
                    if center(at).distance(pos) <= radius {
                        self.remove(at, owner);
                    }
                }
            }
        }
    }
}

#[test]
fn blocking_one_source_lowers_the_overlap_without_draining_it() {
    let mut game = Game::practice(Mode::Core);
    let at = ivec3(0, 25, 0);
    for x in -12..=12 {
        for z in -10..=10 {
            game.terrain.set(at + ivec3(x, -1, z), Block::Stone);
        }
    }
    game.sources = vec![(at, 100), (at + IVec3::X * 4, 100)];
    game.water_dirty = true;
    for tick in 1..=35 {
        game.state.tick = tick;
        game.water_tick();
    }
    let overlap = at + IVec3::X;
    assert_eq!(game.terrain.flow(overlap), Some(Flow::Stream(1)));
    game.terrain.take_edits();
    game.terrain.set(at, Block::Tide);
    game.sources.remove(0);
    game.water_dirty = true;
    game.water_tick();
    assert_eq!(game.terrain.flow(at), None);
    assert_eq!(game.terrain.flow(overlap), Some(Flow::Stream(3)));
    assert!(game.terrain.take_edits().contains(&Edit(overlap, Block::Water, Some(Flow::Stream(3)))));
}
