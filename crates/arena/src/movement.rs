//! Shared kinematic body used for server movement and local input replay.
use crate::{
    DT, Horizontal, Input, Item, Player, direction, key,
    world::{Block, Facing, Terrain, cell},
};
use glam::{IVec3, Vec3, vec3};

pub const RADIUS: f32 = 0.305;
pub const BODY: f32 = 1.8;
const EPS: f32 = 0.0002;
const LOW: Vec3 = vec3(-RADIUS, 0., -RADIUS);
const HIGH: Vec3 = vec3(RADIUS, BODY, RADIUS);

pub fn intersects(pos: Vec3, block: IVec3) -> bool {
    let c = block.as_vec3();
    (pos + HIGH - Vec3::splat(EPS)).cmpgt(c).all()
        && (pos + LOW + Vec3::splat(EPS)).cmplt(c + Vec3::ONE).all()
}

#[derive(Clone, Copy)]
enum Layer {
    Body,
    Water,
    Ladder,
}

struct Contact {
    min: Vec3,
    max: Vec3,
}

fn contact(terrain: &Terrain, pos: Vec3, layer: Layer) -> Option<Contact> {
    let low = pos + LOW + Vec3::splat(EPS);
    let high = pos + HIGH - Vec3::splat(EPS);
    let a = cell(low);
    let b = cell(high);
    for y in a.y..=b.y {
        for x in a.x..=b.x {
            for z in a.z..=b.z {
                let p = IVec3::new(x, y, z);
                let block = terrain.get(p);
                let v = p.as_vec3();
                let overlap = |(min, max): (Vec3, Vec3)| {
                    let (min, max) = (v + min, v + max);
                    (high.cmpgt(min).all() && low.cmplt(max).all()).then_some(Contact { min, max })
                };
                match (layer, block) {
                    (Layer::Body, Block::Stair(dir)) => {
                        // Test the upper tread first when a body spans the riser.
                        if let Some(hit) = dir.steps().into_iter().rev().find_map(overlap) {
                            return Some(hit);
                        }
                    }
                    (Layer::Ladder, Block::Ladder(d)) => {
                        if let Some(hit) = overlap(d.rails()) {
                            return Some(hit);
                        }
                    }
                    (Layer::Body, b) if b.solid() => return Some(Contact { min: v, max: v + Vec3::ONE }),
                    (Layer::Water, Block::Water) => return Some(Contact { min: v, max: v + Vec3::ONE }),
                    _ => {}
                }
            }
        }
    }
    None
}

pub fn climbing(terrain: &Terrain, pos: Vec3) -> bool {
    contact(terrain, pos, Layer::Ladder).is_some()
}

pub fn supported(terrain: &Terrain, pos: Vec3) -> bool {
    contact(terrain, pos - Vec3::Y * 0.06, Layer::Body).is_some()
}

/// Intersect a ray segment with a player's full body. Used by melee and swept arrows.
pub fn body_hit(origin: Vec3, dir: Vec3, max: f32, pos: Vec3, margin: f32) -> Option<f32> {
    let mut near: f32 = 0.;
    let mut far = max;
    for axis in 0..3 {
        let min = pos[axis] + LOW[axis] - margin - origin[axis];
        let max = pos[axis] + HIGH[axis] + margin - origin[axis];
        if dir[axis].abs() < 0.00001 {
            if min > 0. || max < 0. {
                return None;
            }
            continue;
        }
        let a = min / dir[axis];
        let b = max / dir[axis];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
        if near > far {
            return None;
        }
    }
    Some(near)
}

#[derive(Default)]
pub struct Motion {
    pub fall_damage: i16,
    pub saved: bool,
    pub spring: bool,
}

pub(super) fn desired_velocity(p: &Player, input: Input, carrying: bool) -> Vec3 {
    let mut f = direction(input.yaw, 0.);
    // The bridge tool chooses a cardinal face. Match it for a straight walk so
    // a few degrees of mouse drift won't strand a builder on a narrow edge.
    if p.grounded
        && input.pitch < 0.35
        && input.held(key::ACTION)
        && input.held(key::FORWARD)
        && !input.held(key::LEFT | key::RIGHT | key::BACK)
        && matches!(input.item, Item::Brick | Item::Stair)
    {
        let grid = Facing::from_dir(f).dir().as_vec3();
        if f.dot(grid) > 0.96 {
            f = grid;
        }
    }
    let r = f.cross(Vec3::Y);
    let held = |key| if input.held(key) { 1. } else { 0. };
    let wish = (f * (held(key::FORWARD) - held(key::BACK)) + r * (held(key::RIGHT) - held(key::LEFT)))
        .normalize_or_zero();
    let speed = if input.held(key::SNEAK) {
        2.45
    } else if p.draw > 0 {
        3.2
    } else if input.held(key::SPRINT) {
        7.65
    } else {
        5.35
    };
    wish * speed * if carrying { 0.91 } else { 1. }
}

pub fn advance(p: &mut Player, terrain: &Terrain, input: Input, carrying: bool) -> Motion {
    let mut motion = Motion::default();
    if p.vacant {
        return motion;
    }
    // Prediction and the room both keep the final impulse, without air steering.
    let input = if p.alive() { input } else { Input::facing(p) };
    p.yaw = input.yaw;
    p.pitch = input.pitch;
    p.sneaking = input.held(key::SNEAK);
    p.wet = contact(terrain, p.pos, Layer::Water).is_some();
    let desired = desired_velocity(p, input, carrying);
    let accel = if !p.alive() && !p.grounded {
        0.
    } else if p.knock > 0 {
        5.
    } else if p.grounded {
        68.
    } else {
        18.
    };
    p.vel += (desired - p.vel.flat()).clamp_length_max(accel * DT);
    p.knock = p.knock.saturating_sub(1);

    if p.grounded {
        p.coyote = 3;
    } else {
        p.coyote = p.coyote.saturating_sub(1);
    }
    if p.wet {
        motion.saved = p.vel.y < -15.;
        p.vel *= vec3(0.82, 0.5, 0.82);
        p.vel.y = if input.held(key::JUMP) { 4.8 } else { (p.vel.y - 0.45).max(-3.) };
    } else if p.alive() && climbing(terrain, p.pos) && p.knock == 0 {
        p.coyote = 0;
        p.vel.y = if p.sneaking {
            0.
        } else if input.held(key::JUMP | key::FORWARD) {
            4.65
        } else {
            -2.4
        };
    } else if input.held(key::JUMP) && p.coyote > 0 {
        let spring = terrain.get(cell(p.pos - Vec3::Y * 0.05)) == Block::Spring;
        p.vel.y = if spring { 23.8 } else { 8.55 };
        motion.spring = spring;
        p.coyote = 0;
    } else {
        p.vel.y = (p.vel.y - 26. * DT).max(-43.);
    }

    // Substep high-speed falls and blast impulses to avoid tunnelling through one-block floors.
    let can_step = p.alive() && p.grounded && p.vel.y <= 0. && p.knock == 0;
    let bridging = input.held(key::ACTION)
        && input.held(key::FORWARD)
        && input.pitch < 0.35
        && matches!(input.item, Item::Brick | Item::Stair);
    let ledge_lock = (p.sneaking || bridging) && can_step;
    let can_auto_jump = can_step && !ledge_lock && !p.wet && p.coyote > 0;
    p.grounded = false;
    let steps = ((p.vel.abs().max_element() * DT / 0.29).ceil() as i32).max(1);
    for _ in 0..steps {
        for axis in [0, 2, 1] {
            let speed = p.vel[axis];
            if speed == 0. {
                continue;
            }
            let mut next = p.pos;
            next[axis] += speed * DT / steps as f32;
            if let Some(hit) = contact(terrain, next, Layer::Body) {
                // Step half a block only when the raised body also fits under the ceiling.
                if can_step
                    && axis != 1
                    && hit.max.y - p.pos.y <= 0.5 + EPS
                    && contact(terrain, next.with_y(hit.max.y), Layer::Body).is_none()
                {
                    p.pos = next.with_y(hit.max.y);
                    continue;
                }
                // Launch only on contact. A timed manual jump preserves horizontal
                // speed, while an assisted jump has to accelerate again at the wall.
                if can_auto_jump
                    && axis != 1
                    && desired[axis] * speed > 0.
                    && (hit.max.y - p.pos.y - 1.).abs() <= EPS
                    && contact(terrain, p.pos.with_y(hit.max.y), Layer::Body).is_none()
                    && contact(terrain, next.with_y(hit.max.y), Layer::Body).is_none()
                {
                    p.vel.y = 8.;
                    p.coyote = 0;
                }
                if axis == 1 && speed < 0. {
                    p.grounded = true;
                    if speed < -18. && !p.wet {
                        motion.fall_damage = ((speed * speed - 324.) / 9.5).ceil() as i16;
                    }
                }
                next[axis] = if speed > 0. { hit.min[axis] - HIGH[axis] } else { hit.max[axis] - LOW[axis] };
                p.vel[axis] = 0.;
            } else if ledge_lock && axis != 1 && !supported(terrain, next) {
                p.vel[axis] = 0.;
                continue;
            }
            p.pos = next;
            if axis == 1 && !p.wet && contact(terrain, p.pos, Layer::Water).is_some() {
                p.wet = true;
                motion.saved = speed < -15.;
                p.vel.y = p.vel.y.max(-3.);
            }
        }
    }
    motion
}
