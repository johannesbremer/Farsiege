//! A high flank starts at a real pier. Only the waypoints are fixed. Every rung,
//! step and span has to be placed, and teammates can use the completed route.
use super::*;

#[derive(Clone, Copy, Default)]
pub(super) enum Sky {
    #[default]
    Approach,
    Climb,
    Edge,
    Turn,
    Rise(f32),
    Cross,
    Dive(Vec3),
    Done,
}

impl Brain {
    pub(super) fn sky_route(&mut self, p: &Player, s: &State, w: &Terrain) -> Option<Input> {
        if p.id / 2 != 2 || matches!(self.sky, Sky::Done) {
            return None;
        }
        if self.age > HZ * 32
            || p.deaths % 3 == 1
            || (self.age == 1 && p.pos.distance(s.arena.spawn(p.id)) > 4.)
            || (matches!(self.sky, Sky::Approach) && s.flags[p.team() as usize] != Flag::Home)
            || s.carrying(p.id)
            || (p.pos.y < 8.5 && !matches!(self.sky, Sky::Dive(_)))
        {
            self.sky = Sky::Done;
            return None;
        }
        let sign = p.team().sign() as f32;
        // Switch sides and equipment on rematches.
        let ladder = (s.round + p.id as u32 + p.deaths as u32 / 3).is_multiple_of(2);
        let at = |x: f32, z: f32| vec3(x * sign + 0.5, 17., z * sign + 0.5);
        let (lane, facing) = (if ladder { 10. } else { 9. }, -sign * Vec3::X);
        let mut order = Input::facing(p);
        order.item = Item::Blade;
        match self.sky {
            Sky::Approach => {
                let launch = at(21., lane).with_y(9.);
                let diff = (launch - p.pos).flat();
                if diff.length() > 1.15 {
                    self.travel(p, w, launch, s.tick, true, &mut order);
                } else if diff.length() > 0.29 {
                    order.look(diff);
                    order.keys = key::FORWARD;
                } else if p.grounded && p.vel.xz_len() < 1. {
                    self.sky = Sky::Climb;
                }
            }
            Sky::Climb => {
                if p.pos.y >= 16.97 {
                    if ladder && (p.pos.x - 0.5).abs() > 18.1 {
                        order.look(facing);
                        order.keys = key::FORWARD;
                    } else {
                        self.sky = Sky::Edge;
                    }
                } else if self.age > 12 * HZ {
                    self.sky = Sky::Done;
                    return None;
                } else if ladder {
                    let wall = ivec3(18 * p.team().sign(), 9, 10 * p.team().sign());
                    if !w.get(wall).full() {
                        self.sky = Sky::Done;
                        return None;
                    }
                    order.item = Item::Ladder;
                    order.look(facing - Vec3::Y * 0.41);
                    let stock = p.pack.ladders;
                    if stock == 0 && !matches!(w.get(wall + IVec3::X * p.team().sign()), Block::Ladder(_)) {
                        order.craft = Some(Recipe::Ladders);
                    }
                    if matches!(w.get(wall + IVec3::X * p.team().sign()), Block::Ladder(_)) {
                        order.keys = key::FORWARD;
                    }
                    order.keys |= key::USE;
                } else {
                    order.item = Item::Stair;
                    order.look(facing - Vec3::Y);
                    order.keys = key::FORWARD | key::SNEAK;
                    let next = cell(p.pos - Vec3::Y * 0.05) + IVec3::Y + facing.as_ivec3();
                    if next.y < 17 && !w.get(next).solid() && p.grounded {
                        order.keys |= key::USE;
                        if p.pack.stairs == 0 {
                            order.craft = Some(Recipe::Stairs);
                        }
                    }
                }
            }
            Sky::Rise(above) => {
                if p.pos.y >= above - 0.03 || p.pos.y < 16.5 {
                    self.sky = Sky::Cross;
                } else {
                    order.item = Item::Stair;
                    order.look(facing - Vec3::Y);
                    order.keys = key::FORWARD | key::SNEAK;
                    if p.grounded && p.pos.y < above - 0.55 {
                        order.keys |= key::USE;
                        if p.pack.stairs == 0 {
                            order.craft = Some(Recipe::Stairs);
                        }
                    }
                }
            }
            Sky::Edge | Sky::Turn | Sky::Cross => {
                // A blast or a missing step can knock us off the high line.
                if p.pos.y < 16.5 {
                    self.sky = Sky::Done;
                    return None;
                }
                let goal = match self.sky {
                    Sky::Edge => at(12., lane),
                    Sky::Turn => at(12., 2.),
                    _ => at(-23., 2.),
                };
                let delta = (goal - p.pos).flat();
                if matches!(self.sky, Sky::Cross) {
                    // Drop on a player fighting below if there is actual ground beneath them.
                    let victim = s
                        .players
                        .iter()
                        .filter(|a| a.team() != p.team() && a.alive() && p.pos.y - a.pos.y > 6.)
                        .filter(|a| (a.pos - p.pos).xz_len() < 5.6 && (a.pos.z - p.pos.z).abs() > 1.4)
                        .find(|a| movement::supported(w, a.pos));
                    if let Some(enemy) = victim {
                        self.sky = Sky::Dive(enemy.pos);
                    } else if delta.length() < 0.45 {
                        self.sky = Sky::Dive(at(-30., 0.));
                    }
                }
                if delta.length() < 0.45 {
                    self.sky = match self.sky {
                        Sky::Edge => Sky::Turn,
                        Sky::Turn => {
                            // Trade extra time and materials for a three-block height
                            // advantage when another builder is on the skyline.
                            let rival = s
                                .players
                                .iter()
                                .filter(|a| a.alive() && p.team() != a.team() && a.pos.y >= p.pos.y - 0.2)
                                .filter(|a| a.pos.distance(p.pos) < 24. && w.visible(p.eye(), a.eye()))
                                .map(|a| a.pos.y)
                                .max_by(f32::total_cmp);
                            if let Some(y) = rival {
                                Sky::Rise((y.ceil() + 3.).min(p.pos.y.floor() + 7.))
                            } else {
                                Sky::Cross
                            }
                        }
                        other => other,
                    };
                    order.keys = key::SNEAK;
                } else {
                    order.look(delta);
                    order.pitch = -0.85;
                    let step = world::Facing::from_dir(delta).dir();
                    let foot = cell(p.pos - Vec3::Y * 0.05);
                    let run = delta.length() > 2.5 && (1..=2).all(|n| w.get(foot + n * step).solid());
                    if run {
                        order.keys = key::SPRINT | key::FORWARD;
                    } else {
                        order.keys = key::SNEAK | key::FORWARD;
                        if p.grounded {
                            order.keys |= key::USE;
                            order.item = Item::Brick;
                        }
                    }
                }
            }
            Sky::Dive(target) => {
                if p.pos.y < 14. || p.grounded && p.pos.y < 16.5 {
                    self.sky = Sky::Done;
                    return None;
                }
                let diff = (target - p.pos).flat();
                order.look(diff);
                if diff.length() > 0.85 {
                    order.keys = key::FORWARD;
                    if diff.length() > 3. {
                        order.keys |= key::SPRINT;
                    }
                }
                if p.grounded {
                    order.keys |= key::JUMP;
                }
            }
            Sky::Done => return None,
        }
        Some(order)
    }
}
