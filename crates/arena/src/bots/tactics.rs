use super::*;

impl Brain {
    // Look toward a sound first. An unfamiliar target must stay visible before a strike.
    pub(super) fn acquire(&mut self, p: &Player, e: &Player, s: &State, order: &mut Input) -> bool {
        let (speed, delay) = match s.skill {
            BotSkill::Easy => (0.21, 9),
            BotSkill::Hard => (0.45, 3),
            _ => (0.31, 6),
        };
        let angle = order.yaw - p.yaw;
        let delta = angle.sin().atan2(angle.cos());
        if self.focus != Some(e.id) || s.tick > self.seen_at + 6 {
            self.focus = Some(e.id);
            self.ready_at = s.tick + delay;
        }
        self.seen_at = s.tick;
        if delta.abs() > speed {
            order.yaw = p.yaw + delta.signum() * speed;
            return false;
        }
        s.tick >= self.ready_at
    }

    pub(super) fn avoid_fire(p: &Player, s: &State, w: &Terrain, cmd: &mut Input) {
        if !p.grounded || p.wet || cmd.held(key::JUMP | key::ACTION) {
            return;
        }
        let walk = movement::desired_velocity(p, *cmd, s.carrying(p.id));
        let stop = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
        for shot in &s.shots {
            let gravity = match shot.kind {
                ShotKind::Arrow => 12.,
                ShotKind::Shell => CANNON_GRAVITY,
                _ => continue,
            };
            if Team::of(shot.owner) == p.team() {
                continue;
            }
            // Closest horizontal approach relative to the intended walk.
            let relative = (shot.vel - walk).flat();
            let gap = p.pos - shot.pos;
            let t = gap.dot(relative) / relative.length_squared().max(1.);
            if !(0.0..=0.45).contains(&t) || t > shot.fuse as f32 * DT {
                continue;
            }
            let impact = shot.pos + shot.vel * t - Vec3::Y * (0.5 * gravity * t * (t + DT));
            let offset = p.pos + walk * t - impact;
            if offset.xz_len() > 0.8 || !(-2.1..=0.2).contains(&offset.y) || !w.visible(p.eye(), shot.pos) {
                continue;
            }
            cmd.keys &= !stop;
            // Brake before crossing the shot. If already in its path, step off it.
            let side = shot.vel.cross(Vec3::Y).normalize_or_zero();
            let distance = gap.dot(side);
            if distance.abs() < 0.8 {
                let away = side * distance.signum();
                let forward = direction(cmd.yaw, 0.);
                let right = forward.cross(Vec3::Y);
                let (dir, positive, negative) = if away.dot(forward).abs() > away.dot(right).abs() {
                    (forward, key::FORWARD, key::BACK)
                } else {
                    (right, key::RIGHT, key::LEFT)
                };
                let mut options = [(dir, positive), (-dir, negative)];
                if dir.dot(away) < 0. {
                    options.reverse();
                }
                for (step, key) in options {
                    if [0.6, 1.4].into_iter().all(|d| movement::supported(w, p.pos + step * d))
                        && w.visible(p.eye(), p.eye() + step * 1.4)
                    {
                        cmd.keys |= key;
                        break;
                    }
                }
            }
            return;
        }

        // Leave a teammate's drawn bow a clear sight line while they aim.
        if walk != Vec3::ZERO
            && s.players.iter().any(|ally| {
                ally.id != p.id
                    && ally.team() == p.team()
                    && ally.alive()
                    && ally.draw > 0
                    && movement::body_hit(ally.eye(), ally.dir(), 12., p.pos + walk * 0.18, 0.15).is_some()
                    && movement::body_hit(ally.eye(), ally.dir(), 12., p.pos, 0.15).is_none()
                    && w.visible(ally.eye(), p.eye())
            })
        {
            cmd.keys &= !stop;
        }
    }

    pub(super) fn evade(p: &Player, s: &State, w: &Terrain) -> Option<Input> {
        let charge = s
            .shots
            .iter()
            .filter(|a| {
                a.kind == ShotKind::Tnt
                    && a.pos.distance_squared(p.pos) < 7.5 * 7.5
                    && w.visible(p.eye(), a.pos + Vec3::Y * 0.1)
            })
            .min_by_key(|a| a.fuse)?;
        let impact = charge.pos + charge.vel * DT * f32::from(charge.fuse.min(8));
        let away = (p.pos - impact).flat().normalize_or(Vec3::X);
        let side = away.cross(Vec3::Y);
        let mut cmd = Input::facing(p);
        cmd.item = Item::Blade;
        // Prefer supported ground, including the space needed to brake on a bridge.
        for dir in [away, side, -side] {
            if [0.7, 1.5].into_iter().all(|d| movement::supported(w, p.pos + dir * d))
                && w.visible(p.eye(), p.eye() + dir * 1.5)
            {
                cmd.look(dir);
                cmd.keys = key::FORWARD | key::SPRINT;
                return Some(cmd);
            }
        }
        cmd.keys = key::SNEAK;
        if p.refill == 0 && p.pos.distance(charge.pos) < 4. {
            cmd.look(charge.pos - Vec3::Y * 0.5 - p.eye());
            cmd.item = Item::Bucket;
            cmd.keys |= key::ACTION;
        }
        Some(cmd)
    }
}
