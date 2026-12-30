//! Roles spend time on different opening moves. Every action still has to land a legal raycast.
use super::*;
use crate::world::{Block, REACH};

impl Brain {
    pub(super) fn gear(&self, p: &Player, s: &State, w: &Terrain) -> Option<Input> {
        let role = (p.id / 2) % 8;
        let recipe = match role {
            1 if (s.round + p.deaths as u32).is_multiple_of(2) => Recipe::Blade,
            1 => Recipe::Axe,
            3 => Recipe::Plate,
            _ => return None,
        };
        if recipe.full(&p.pack)
            || self.age > HZ * 5
            || p.pos.x.abs() < if s.arena == Arena::Breakwater { 26. } else { 34. }
            || !p.grounded
        {
            return None;
        }
        let mut order = Input { item: Item::Axe, ..Input::facing(p) };
        if recipe.available(p) {
            order.craft = Some(recipe);
            return Some(order);
        }
        // Leave the last two deposits for human teammates.
        if p.id >= 16
            && s.arena.iron_nodes(p.team()).iter().filter(|&&at| w.get(at) == Block::Iron).count() <= 2
        {
            return None;
        }
        // The raider works the outside of the pile. Leave blocks free for a human teammate.
        let at = s
            .arena
            .iron_nodes(p.team())
            .into_iter()
            .filter(|&at| w.get(at) == Block::Iron && p.eye().distance(center(at)) < REACH)
            .filter(|&at| !s.players.iter().any(|a| a.id != p.id && a.alive() && a.mining == Some(at)))
            .filter(|&at| {
                w.pick(p.eye(), (center(at) - p.eye()).normalize(), REACH, false)
                    .is_some_and(|h| h.voxel == at)
            })
            .min_by_key(|&at| {
                (
                    at != p.mining.unwrap_or(IVec3::ZERO),
                    if role == 1 { at.z.abs() < 6 } else { at.z.abs() > 5 },
                    (p.eye().distance_squared(center(at)) * 100.) as u32,
                )
            })?;
        order.look(center(at) - p.eye());
        order.keys = key::ACTION;
        Some(order)
    }

    /// The sentry strips the paving beside the most exposed approach. Stop on contact
    /// with the other team and never delay flag recovery to dig.
    pub(super) fn trench(&mut self, p: &Player, s: &State, w: &Terrain) -> Option<Input> {
        if self.age > HZ * 8 || p.id / 2 != 3 || !p.grounded || s.missing_flag(p.team()).is_some() {
            return None;
        }
        let sign = -p.team().sign();
        let base = s.arena.objective(p.team()) - IVec3::Y * 2;
        let stand = center(base + ivec3(2 * sign, 0, 2 * sign)) + Vec3::Y * 0.5;
        let mut order = Input::facing(p);
        if (p.pos - stand).xz_len() > 0.75 {
            order.item = Item::Blade;
            self.travel(p, w, stand, s.tick, false, &mut order);
            return Some(order);
        }
        if p.vel.xz_len() > 0.3 {
            return Some(order);
        }
        for (x, z) in [(2, 1), (3, 1), (1, 2), (3, 2)] {
            let at = base + ivec3(x * sign, 0, z * sign);
            let block = w.get(at);
            if w.get(at - IVec3::Y) != Block::Bedrock || !w.get(at + IVec3::Y).replaceable() {
                continue;
            }
            if matches!(block, Block::Tile | Block::Copper) {
                order.look(center(at) + Vec3::Y * 0.46 - p.eye());
                if !w
                    .pick(p.eye(), direction(order.yaw, order.pitch), REACH, false)
                    .is_some_and(|h| h.voxel == at)
                {
                    continue;
                }
                order.item = Item::Axe;
                order.keys = key::ACTION;
            } else if block.replaceable() {
                order.look(center(at) - Vec3::Y * 0.5 - p.eye());
                if !w
                    .pick(p.eye(), direction(order.yaw, order.pitch), REACH, false)
                    .is_some_and(|h| h.outside() == at)
                {
                    continue;
                }
                order.item = Item::Button;
                if p.pack.buttons == 0 && Recipe::Buttons.available(p) {
                    order.craft = Some(Recipe::Buttons);
                }
                order.keys = key::ACTION;
            } else {
                continue;
            }
            return Some(order);
        }
        None
    }
}

impl Brain {
    /// An assault builder can screen the sides of the entry lane. A button denies
    /// that entire post until the builder can see and mine it at close range.
    pub(super) fn shelter(&mut self, p: &Player, s: &State, w: &Terrain) -> Option<Input> {
        let enemy = p.team().other();
        if self.cover_ticks >= 36
            || (p.id / 2) % 8 != 1
            || p.bricks == 0
            || !p.grounded
            || s.missing_flag(enemy).is_some()
            || p.pos.distance(s.arena.home(enemy)) > 6.
        {
            return None;
        }
        let sign = -enemy.sign();
        let base = s.arena.objective(enemy) - IVec3::Y * 2;
        for side in [sign, -sign] {
            let at = base + ivec3(2 * sign, 0, side);
            let mut order = Input::facing(p);
            let shot = |input: &Input| w.pick(p.eye(), direction(input.yaw, input.pitch), REACH, false);
            if w.get(at) == Block::Button {
                order.look(center(at) - Vec3::Y * 0.42 - p.eye());
                if !shot(&order).is_some_and(|h| h.voxel == at) {
                    continue;
                }
                order.item = Item::Axe;
                order.keys = key::ACTION;
            } else {
                let Some(post) =
                    [at, at + IVec3::Y, at + IVec3::Y * 2].into_iter().find(|&v| w.get(v).replaceable())
                else {
                    continue;
                };
                if s.players.iter().any(|a| a.alive() && movement::intersects(a.pos, post)) {
                    continue;
                }
                order.look(center(post) - Vec3::Y * 0.5 - p.eye());
                if !shot(&order).is_some_and(|h| h.outside() == post) {
                    continue;
                }
                order.item = Item::Brick;
                order.keys = key::ACTION;
            }
            self.cover_ticks += 1;
            return Some(order);
        }
        None
    }
}
