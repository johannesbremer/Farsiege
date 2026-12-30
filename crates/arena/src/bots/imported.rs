//! Guide squads around the large voids before planning individual steps.
// Coordinates along the attack axis increase in the direction of travel.
use super::*;

fn waypoint(arena: Arena, start: IVec3, goal: IVec3, id: usize) -> IVec3 {
    let sign = (goal.x - start.x).signum();
    let x = start.x * sign;
    let end = goal.x * sign;
    let at = |along, y, z| ivec3(along * sign, y, z);
    let squad = (id / 2 % 5) as i32 - 2;
    match arena {
        Arena::Highlands if x < 67 && end >= 69 => {
            let bank = if start.z.abs() > 9 {
                start.z.signum()
            } else if goal.z != 0 {
                goal.z.signum()
            } else {
                sign
            };
            if x < -55 {
                at(-53, 30, bank * 24)
            } else if x < 37 {
                at(39, 27, bank * (16 + squad * 2))
            } else {
                at(69, 31, bank * 24)
            }
        }
        Arena::Summit if end >= 80 => {
            let bank = if start.z.abs() > 16 {
                start.z.signum()
            } else if goal.z != 0 {
                goal.z.signum()
            } else {
                sign
            };
            if x < -116 {
                at(-114, 14, bank * 44)
            } else if x < -64 && start.z.abs() > 30 {
                at(-61, 12, bank * 45)
            } else if x < -35 {
                at(-33, 10, bank * (7 + squad * 2))
            } else if x < 32 {
                at(34, 10, bank * (7 + squad * 2))
            } else if x < 64 && goal.z.abs() > 50 {
                at(66, 12, bank * 50)
            } else if x < 116 && end > 155 {
                at(118, 13, bank * 45)
            } else {
                goal
            }
        }
        _ => goal,
    }
}

// Bounded, height-aware search. Prefer a walkable detour to mining a wall
// or bridging a gap. Recheck the next step against live edits every tick.
fn path(w: &Terrain, start: IVec3, goal: IVec3) -> Vec<IVec3> {
    const R: i32 = 16;
    const W: i32 = 2 * R + 1;
    let index = |p: IVec3| ((p.z - start.z + R) * W + p.x - start.x + R) as usize;
    let distance = |p: IVec3| (goal.x - p.x).abs() + (goal.z - p.z).abs();
    let mut costs = [i32::MAX; (W * W) as usize];
    let mut parent = [IVec3::ZERO; (W * W) as usize];
    let mut open = BinaryHeap::new();
    let mut best = start;
    costs[index(start)] = 0;
    open.push(Reverse((0, 0, start.to_array())));
    while let Some(Reverse((_, cost, key))) = open.pop() {
        let p = IVec3::from_array(key);
        if cost != costs[index(p)] {
            continue;
        }
        if distance(p) < distance(best) {
            best = p;
        }
        if distance(p) == 0 || (p - start).abs().max_element() >= R {
            break;
        }
        for dir in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
            let mut n = p + dir;
            let i = index(n);
            if cost + 10 >= costs[i] || !w.contains_cell(n) {
                continue;
            }
            let mut weight = 10;
            if w.get(n).solid()
                && !w.get(n + IVec3::Y).solid()
                && !w.get(n + IVec3::Y * 2).solid()
                && !w.get(p + IVec3::Y * 2).solid()
            {
                n.y += 1;
                weight += 3;
            } else if !w.get(n - IVec3::Y).solid() {
                if w.get(n - IVec3::Y * 2).solid() {
                    n.y -= 1;
                } else {
                    weight += 15;
                }
            }
            for at in [n, n + IVec3::Y] {
                let b = w.get(at);
                if b.solid() {
                    weight += if b.breakable() { 55 } else { 1000 };
                }
            }
            let g = cost + weight;
            if g < costs[i] {
                costs[i] = g;
                parent[i] = p;
                open.push(Reverse((g + distance(n) * 13, g, n.to_array())));
            }
        }
    }
    let mut steps = Vec::new();
    while best != start {
        steps.push(best);
        best = parent[index(best)];
    }
    steps
}

impl Brain {
    pub(super) fn travel_height_aware(
        &mut self,
        p: &Player,
        w: &Terrain,
        target: Vec3,
        tick: u32,
        out: &mut Input,
    ) {
        let here = cell(p.pos + Vec3::Y * 0.05);
        let goal = waypoint(w.arena, here, cell(target), p.id);
        self.track_progress(p);
        if p.grounded
            && (self.path.is_empty()
                || self.rethink <= tick
                || self.stuck == 14
                || (self.goal - goal).abs().max_element() > 4)
        {
            self.goal = goal;
            self.path = path(w, here, goal);
            self.rethink = tick + 24 + (p.id as u32 % 8);
        }
        while self.path.last().is_some_and(|&n| (center(n) - p.pos).xz_len() < 0.5) {
            self.path.pop();
        }
        let next = self.path.last().copied().unwrap_or(goal);
        let delta = (center(next) - p.pos).flat();
        if delta.length() < 0.25 {
            return;
        }
        out.look(delta);
        out.keys = key::FORWARD | key::SPRINT;
        if p.wet {
            out.keys |= key::JUMP;
        }
        if !p.grounded {
            return;
        }
        let ahead = here + world::Facing::from_dir(delta).dir();
        let head = ahead + IVec3::Y;
        let obstacle = if w.get(head).solid() { head } else { ahead };
        if w.get(obstacle).solid() {
            if obstacle == ahead && !w.get(head + IVec3::Y).solid() {
                out.keys |= key::JUMP;
            } else if w.get(obstacle).breakable() {
                out.look(center(obstacle) - p.eye());
                out.keys = key::ACTION;
                out.item = Item::Axe;
            }
        } else if !w.get(ahead - IVec3::Y).solid() && !w.get(ahead - IVec3::Y * 2).solid() {
            out.item = Item::Brick;
            out.keys = key::SNEAK | key::ACTION | key::FORWARD;
            out.pitch = -0.93;
        }
    }
}
