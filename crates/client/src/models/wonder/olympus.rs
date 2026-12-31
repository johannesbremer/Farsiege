use super::{Batch, GOLD, Part, TAU, disc, haze, sample, tint};
use bevy::prelude::*;

const MARBLE: u32 = 0xfff8ec;
const SHADOW: u32 = 0xb6c4df;

// Packed by scripts/build-statues.py. Centimetres in the sculpt correspond
// to one tenth of a local terrace unit. The last component is baked light.
fn statue(p: &mut Part, data: &[u8]) {
    let count = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
    let (vertices, triangles) = data[4..].split_at(count * 8);
    let marble = Vec4::from(tint(0x38456c, 1.));
    let sun = Vec4::from(tint(0xfff6df, 1.));
    let points = vertices.as_chunks::<8>().0.iter().map(|b| {
        let [x, y, z, light] = std::array::from_fn(|i| i16::from_le_bytes([b[i * 2], b[i * 2 + 1]]) as f32);
        let point = p.pos + p.rot * vec3(x, y, z) * (p.scale / 1000.);
        let shade = marble.lerp(sun, (light / 10000.).powi(2));
        (point, shade.to_array())
    });
    let indices = triangles.as_chunks::<2>().0.iter().map(|&pair| u16::from_le_bytes(pair));
    p.mesh.unlit_mesh(points, indices);
}

pub(super) fn grove(p: &mut Part) {
    for (x, z, h) in [(-2., -1., 10.), (1., 1., 7.), (3., -2., 5.)] {
        p.add(vec3(x, 1., z), vec3(0.7, 2., 0.7), 0x926342);
        for j in 0..4 {
            let w = 2.6 - j as f32 * 0.53;
            p.add(
                vec3(x, 1.5 + h * (0.14 + j as f32 * 0.25), z),
                vec3(w, h * 0.3, w),
                [0x19685e, 0x298269, 0x51a569, 0x8ac566][j],
            );
        }
    }
}

pub(super) fn landscape(stone: &mut Batch, mist: &mut Batch) {
    for (x, z, model) in [
        (228., -148., include_bytes!("../../../../../assets/olympus/discus.bin").as_slice()),
        (228., 148., include_bytes!("../../../../../assets/olympus/artemision.bin").as_slice()),
        (-228., 148., include_bytes!("../../../../../assets/olympus/doryphoros.bin").as_slice()),
        (-228., -148., include_bytes!("../../../../../assets/olympus/apollo.bin").as_slice()),
    ] {
        let pos = vec3(x, 23., z);
        let facing = Quat::from_rotation_y((-pos.x).atan2(-pos.z));
        let scale = 3.7;
        let mut p = Part::new(stone, pos, facing, scale);
        for side in [-1., 1.] {
            grove(&mut p.child(vec3(side * 8., 0., -2.), Quat::IDENTITY, 0.79));
        }
        disc(&mut p, -0.5, 12., 1., MARBLE);
        disc(&mut p, -1.3, 12.4, 0.6, GOLD);
        for i in 0..6 {
            disc(
                &mut p,
                -2.6 - i as f32 * 2.,
                11.5 - i as f32 * 1.6,
                2.,
                if i % 2 == 0 { SHADOW } else { 0x859cc6 },
            );
        }
        // Fluted brackets and hanging gold drops follow the octagonal terrace.
        for i in 0..24 {
            let angle = i as f32 * TAU / 24.;
            let q = Quat::from_rotation_y(angle);
            let mut bracket = p.child(Vec3::ZERO, q, 1.);
            bracket.add(vec3(0., -2.65, 11.6), vec3(1., 2., 0.8), MARBLE);
            bracket.add(vec3(0., -3.65, 11.6), vec3(1.1, 0.45, 0.9), GOLD);
            if i % 3 == 0 {
                let h = 2. + sample(i + 19) * 5.;
                bracket.add(vec3(0., -3.8 - h * 0.5, 11.6), vec3(0.19, h, 0.19), 0xb57138);
                bracket.turn(
                    vec3(0., -3.8 - h, 11.6),
                    Vec3::splat(1.),
                    Quat::from_rotation_z(TAU / 8.),
                    GOLD,
                );
            }
        }
        disc(&mut p, 0.35, 7., 0.7, SHADOW);
        disc(&mut p, 0.8, 6.7, 0.2, GOLD);
        disc(&mut p, 1.1, 6.45, 0.4, 0x536689);
        statue(&mut p.child(Vec3::Y * 1.3, Quat::IDENTITY, 1.), model);
        haze(mist, pos - Vec3::Y * 16., 95., 44., 0xfff6df);
    }
}
