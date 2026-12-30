//! Cache the resting surface with the chunk. Only the small, exposed parts of
//! bucket flows need new positions and highlights as the current moves.
use super::{Batch, TILES};
use bevy::prelude::*;
use rift_arena::world::{Block, Flow, Terrain};
use std::collections::HashMap;

const N: usize = 6;
const ROW: usize = N + 1;

#[derive(Clone, Copy, Default)]
struct Sample {
    depth: f32,
    shore: f32,
    spring: f32,
    column: f32,
}

pub struct Fall {
    pub lip: [Vec3; 2],
    pub normal: Vec3,
    pub colors: [[f32; 4]; 2],
    pub tile: u32,
}

impl Fall {
    pub fn draw(&self, mesh: &mut Batch, time: f32) {
        // Evaluate shared corners in world space so adjacent strips stay joined.
        let [a, b] = self.lip;
        let end = |mut v: Vec3| {
            let phase = v.x * 1.7 + v.z * 2.3;
            v.y -= 22. + 3. * phase.sin() + 2. * (phase + time * 2.4).sin();
            v
        };
        let clear = [1., 1., 1., 0.];
        mesh.quad(
            [end(a), end(b), b, a],
            self.normal,
            [clear, clear, self.colors[1], self.colors[0]],
            self.tile,
        );
    }
}

pub struct Surface {
    base: Vec3,
    samples: [Sample; ROW * ROW],
    sides: [bool; 4],
    source: bool,
    previous: [f32; ROW * ROW],
    changed: f32,
}

// Quadratic B-spline weights. Adjacent patches use exactly the same samples
// and tangents along their shared edge, including across chunk boundaries.
fn weights(x: f32) -> [f32; 3] {
    [0.5 * (1. - x).powi(2), 0.75 - (x - 0.5).powi(2), 0.5 * x * x]
}

impl Surface {
    pub fn new(w: &Terrain, p: IVec3, flow: Flow) -> Self {
        let drop = w.get(p - IVec3::Y) == Block::Water;
        let cells: [_; 9] = std::array::from_fn(|i| {
            let at = p + ivec3(i as i32 % 3 - 1, 0, i as i32 / 3 - 1);
            let block = w.get(at);
            let level = w.flow(at);
            let column = block == Block::Water && w.get(at + IVec3::Y) == Block::Water;
            let depth = match level {
                _ if column => 1.,
                Some(Flow::Source) => 1.,
                Some(Flow::Stream(n)) => 1. - 0.125 * n.min(7) as f32,
                None => 0.905,
            };
            (block, level, column, depth)
        });
        let samples = std::array::from_fn(|i| {
            let x = (i % ROW) as f32 / N as f32;
            let z = (i / ROW) as f32 / N as f32;
            let mut s = Sample::default();
            let mut wet = 0.;
            for (j, &(block, level, column, depth)) in cells.iter().enumerate() {
                let weight = weights(x)[j % 3] * weights(z)[j / 3];
                if block == Block::Water {
                    wet += weight;
                    s.depth += depth * weight;
                    s.column += if column { weight } else { 0. };
                    if level == Some(Flow::Source) {
                        let dx = x + 0.5 - (j % 3) as f32;
                        let dz = z + 0.5 - (j / 3) as f32;
                        s.spring = s.spring.max((1. - dx.hypot(dz)).max(0.));
                    }
                } else if !block.full() {
                    s.shore += weight;
                }
            }
            s.depth /= wet;
            // Keep the source high and the waterfall lip connected to its shaft.
            s.column = (4. * s.column).min(1.);
            s.depth = s.depth.max(s.column).max((s.spring * 2.).min(1.));
            // Fade to the floor at open banks, retaining the lip above a drop.
            // A corner surrounded by three wet cells still touches a dry bank.
            // Roll the surface down before the mesh reaches that corner.
            let bank = ((s.shore - 0.045) / 0.32).clamp(0., 1.);
            s.shore = bank * bank * (3. - 2. * bank) * (1. - s.column) * (1. - (s.spring * 2.).min(1.));
            if drop && x > 0. && x < 1. && z > 0. && z < 1. {
                s.shore = 0.;
            }
            s.depth *= 1. - s.shore;
            s
        });
        let sides = [IVec3::NEG_Z, IVec3::Z, IVec3::NEG_X, IVec3::X].map(|d| {
            let b = w.get(p + d);
            b != Block::Water && !b.full()
        });
        let source = flow == Flow::Source;
        let previous = samples.map(|s| if source && s.spring > 0.5 { s.depth } else { 0. });
        Self { base: p.as_vec3(), samples, sides, source, previous, changed: -1. }
    }

    fn progress(&self, t: f32) -> f32 {
        let u = ((t - self.changed) * 6.).clamp(0., 1.);
        u * u * (3. - 2. * u)
    }

    fn key(&self, i: usize) -> [i32; 3] {
        let p = self.base.as_ivec3();
        [p.x * N as i32 + (i % ROW) as i32, p.y, p.z * N as i32 + (i / ROW) as i32]
    }

    // Preserve visible heights by world vertex so even a newly wet cell starts
    // at exactly the height of its neighbours across a chunk boundary.
    pub fn snapshot(&self, heights: &mut HashMap<[i32; 3], f32>, t: f32) {
        let u = self.progress(t);
        for (i, sample) in self.samples.iter().enumerate() {
            heights.insert(self.key(i), self.previous[i].lerp(sample.depth, u));
        }
    }

    pub fn transition(&mut self, heights: &HashMap<[i32; 3], f32>, t: f32) {
        if t == 0. {
            // A pre-simulated scene is already settled, even with its clock paused.
            return;
        }
        self.changed = t;
        for i in 0..self.samples.len() {
            if let Some(&height) = heights.get(&self.key(i)) {
                self.previous[i] = height;
            }
        }
    }

    pub fn draw(&self, batch: &mut Batch, t: f32, ripples: &[(Vec3, f32)]) {
        let start = batch.positions.len() as u32;
        let progress = self.progress(t);
        for (i, s) in self.samples.iter().enumerate() {
            let x = i % ROW;
            let z = i / ROW;
            let mut point = self.base + vec3(x as f32 / N as f32, 0., z as f32 / N as f32);
            let (a, b) = (point.x, point.z);
            let swell = (2.9 * a + 1.7 * b - 2.4 * t).sin();
            let cross = (3.8 * b - 1.4 * a + 1.8 * t).cos();
            let current = (34. * (1. - s.depth) - t * 5. + swell * 0.7).sin();
            let mut pulse = 0.;
            for &(origin, age) in ripples {
                if (origin.y - point.y).abs() < 1. {
                    let distance = (point.xz() - origin.xz()).length();
                    let d = distance - 4. * age;
                    pulse += (1. - age / 1.5) * (d * 9.).cos() / (1. + d * d * 6.);
                }
            }
            let shore = s.shore;
            let crest = (s.spring * 14. + t * 5. + 0.55 * cross).sin();
            let wave = 0.019 * swell
                + 0.014 * cross
                + 0.023 * current
                + 0.16 * pulse
                + s.spring.powi(3) * (0.13 + 0.08 * crest);
            let rest = self.previous[i].lerp(s.depth, progress);
            let depth = (rest + wave * (1. - s.column) * (rest * 9.).min(1.)).max(0.);
            point.y += depth.max(0.007);
            let glint = (0.40 * swell + 0.33 * cross + 0.27 * current).max(0.).powi(5);
            let foam = (s.spring.powi(3) * 1.7
                + s.spring * crest.max(0.).powi(4)
                + shore * (0.38 + 0.22 * cross)
                + pulse.max(0.)
                + glint)
                .clamp(0., 1.);
            let blue = vec3(0.015, 0.59, 0.68).lerp(vec3(0.009, 0.23, 0.56), depth.min(1.));
            let color = (blue * (1. + 0.13 * current + 0.09 * swell)).lerp(vec3(0.88, 1., 1.), foam);
            let alpha = (0.41 + depth * 0.68 + foam * 0.7).min(1.25) * (rest * 14.).min(1.);
            batch.positions.push(point.to_array());
            batch.colors.push(color.extend(alpha).to_array());
            batch.normals.push(Vec3::Y.to_array());
            batch.uvs.as_mut().expect("water uses the tile atlas").push([0.5 / TILES as f32, 0.5]);
            if x < N && z < N {
                let a = start + i as u32;
                let b = a + ROW as u32;
                batch.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        // Exposed edges are double-sided, including the lip of a drop.
        for (side, (first, step)) in self.sides.iter().zip([(0, 1), (N * ROW, 1), (0, ROW), (N, ROW)]) {
            if !side {
                continue;
            }
            for i in 0..N {
                let k = start as usize + first + i * step;
                let [a, b] = [k, k + step].map(|j| Vec3::from_array(batch.positions[j]));
                let [ca, cb] = [batch.colors[k], batch.colors[k + step]];
                batch.quad(
                    [a, b, b.with_y(self.base.y), a.with_y(self.base.y)],
                    Vec3::Y,
                    [ca, cb, cb, ca],
                    0,
                );
            }
        }
        if self.source {
            // Short ballistic arcs keep the spring readable after the pour subsides.
            for i in 0..9 {
                let phase = i as f32 * 2.4;
                let u = (t * 1.9 + phase).fract();
                let radius = 0.07 + 0.4 * u;
                let height = 1.05 + (0.85 + 0.26 * phase.sin()) * u * (1. - u);
                let pos = self.base + vec3(0.5 + radius * phase.cos(), height, 0.5 + radius * phase.sin());
                batch.cube(pos, Vec3::splat(0.04 * (1. - u * u)), 0xcaffff);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rift_arena::world::Edit;

    #[test]
    fn spring_slopes_through_a_chunk_boundary_and_ripples_move() {
        let mut w = Terrain::new();
        let source = ivec3(-1, 25, 0);
        w.apply(Edit(source, Block::Water, Some(Flow::Source)));
        for i in 1..=7 {
            w.apply(Edit(source + IVec3::X * i, Block::Water, Some(Flow::Stream(i as u8))));
        }
        let patch = |i| {
            let at = source + IVec3::X * i;
            Surface::new(&w, at, w.flow(at).unwrap())
        };
        let middle = ROW * ROW / 2;
        let heights: [f32; 8] = std::array::from_fn(|i| patch(i as i32).samples[middle].depth);
        assert_eq!(heights[0], 1.);
        assert!(heights.windows(2).all(|pair| pair[0] > pair[1]));
        assert!(heights[7] < 0.16);
        let render = |s: Surface, age| {
            let mut mesh = Batch::textured();
            s.draw(&mut mesh, 2., &[(source.as_vec3() + Vec3::splat(0.5), age)]);
            mesh
        };
        let left = render(patch(0), 0.25);
        let right = render(patch(1), 0.25);
        for z in 0..ROW {
            assert_eq!(left.positions[z * ROW + N], right.positions[z * ROW]);
        }
        assert!(right.positions[middle][1] > render(patch(1), 0.5).positions[middle][1]);
        let mut front = patch(7);
        let mut old = HashMap::new();
        patch(6).snapshot(&mut old, 2.);
        front.transition(&old, 2.);
        for z in 0..ROW {
            assert_eq!(front.previous[z * ROW], patch(6).samples[z * ROW + N].depth);
        }
        assert_eq!(front.progress(2.), 0.);
        assert!((front.progress(2. + 1. / 12.) - 0.5).abs() < 0.001);
        assert_eq!(front.progress(2.2), 1.);
    }
}
