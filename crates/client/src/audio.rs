//! Short original impact and movement effects synthesized once at startup.
//! The samples are mono PCM, with sound pressure attenuated by distance in the arena.
use crate::session::{Page, Session};
use bevy::{audio::Volume, prelude::*};
use rift_arena::Effect;

#[derive(Resource)]
pub struct Sounds(Vec<Handle<AudioSource>>);

#[derive(Clone, Copy)]
enum Sound {
    Click,
    Step,
    Swing,
    Thump,
    Clang,
    Snap,
    Rock,
    Splash,
    Fuse,
    Boom,
    Signal,
    Spring,
}
const SAMPLES: [Sound; 12] = [
    Sound::Click,
    Sound::Step,
    Sound::Swing,
    Sound::Thump,
    Sound::Clang,
    Sound::Snap,
    Sound::Rock,
    Sound::Splash,
    Sound::Fuse,
    Sound::Boom,
    Sound::Signal,
    Sound::Spring,
];

fn synth(sound: Sound) -> AudioSource {
    const RATE: u32 = 24000;
    let length = match sound {
        Sound::Click => 0.075,
        Sound::Step => 0.12,
        Sound::Boom => 0.86,
        Sound::Splash | Sound::Signal | Sound::Fuse => 0.52,
        _ => 0.28,
    };
    let n = (length * RATE as f32) as u32;
    let mut wav = Vec::with_capacity((n * 2 + 44) as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + n * 2).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((n * 2).to_le_bytes());

    let mut seed = 12_481u32;
    let mut low = 0.;
    let mut high = 0.;
    for i in 0..n {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (seed >> 8) as f32 / 8_388_608. - 1.;
        low += (noise - low) * 0.073;
        high += (noise - high) * 0.47;
        let t = i as f32 / RATE as f32;
        let u = t / length;
        let sine = |freq: f32| (std::f32::consts::TAU * freq * t).sin();
        let decay = |k: f32| (-u * k).exp();
        let wave = match sound {
            Sound::Click => (sine(840. - u * 430.) * 0.52 + high * 0.25) * decay(7.),
            Sound::Step => (low * 1.14 + high * 0.19 + sine(132. - 45. * u) * 0.12) * decay(5.),
            Sound::Swing => (high - low) * 0.59 * (std::f32::consts::PI * u).sin().powi(3),
            Sound::Thump => (sine(165. - 105. * u) * 0.61 + low * 1.65 + noise * 0.21) * decay(8.),
            Sound::Clang => {
                (sine(1267.) * 0.38 + sine(1693.) * 0.29 + sine(2691.) * 0.14) * decay(5.)
                    + noise * decay(25.) * 0.32
            }
            Sound::Snap => (sine(323. - u * 191.) * 0.38 + high * 0.71) * decay(9.),
            Sound::Rock => (high * 0.81 + low * 1.4) * decay(6.) * (0.6 + sine(37.) * 0.4),
            Sound::Splash => (low + high * 0.42 + noise * 0.17) * (1. - u) * (0.71 + 0.29 * sine(31.)),
            Sound::Fuse => (noise - high) * (0.13 + 0.11 * sine(48.)) * (1. - u),
            Sound::Boom => (low * 2.7 + sine(75. - u * 43.) * 0.41) * decay(4.) + noise * decay(18.) * 0.59,
            Sound::Signal => (sine(697.) * 0.38 + sine(1147.) * 0.22 + low * 0.13) * decay(5.),
            Sound::Spring => (sine(190. + u * 640.) * 0.41 + high * 0.29) * (1. - u).powi(2),
        };
        let sample =
            (wave.tanh() * i16::MAX as f32 * 0.83 * (t * 850.).min(1.) * ((length - t) * 200.).min(1.))
                as i16;
        wav.extend(sample.to_le_bytes());
    }
    AudioSource { bytes: wav.into() }
}

pub fn init(mut commands: Commands, mut audio: ResMut<Assets<AudioSource>>) {
    commands.insert_resource(Sounds(SAMPLES.into_iter().map(|s| audio.add(synth(s))).collect()));
}

pub fn play(
    mut commands: Commands,
    g: Res<Session>,
    sounds: Res<Sounds>,
    mut last: Local<i32>,
    options: Res<crate::session::Options>,
    mut alarm: Local<Option<f32>>,
) {
    if g.muted || options.screenshot.is_some() {
        return;
    }
    let mut sound = |id: Sound, level: f32, speed: f32| {
        if level > 0.015 {
            commands.spawn((
                AudioPlayer::new(sounds.0[id as usize].clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::Linear(level)).with_speed(speed),
            ));
        }
    };
    if g.click {
        sound(Sound::Click, 0.44, 1.);
    }
    if !matches!(g.page, Page::Play | Page::Craft) {
        return;
    }
    let stride = (g.walk / std::f32::consts::PI) as i32;
    if *last != stride && g.me().alive() && g.me().grounded {
        sound(Sound::Step, 0.38, 0.94 + 0.08 * (stride % 2) as f32);
    }
    *last = stride;
    // One local confirmation per frame, even when a blast hits several enemies.
    if g.events.iter().any(|e| e.kind == Effect::Damage && e.actor == g.local && e.target != Some(g.local)) {
        sound(Sound::Click, 0.27, 1.35);
    }
    for event in &g.events {
        let dist = event.pos.distance(g.me().pos);
        let gain = 0.63 / (1. + dist * dist * 0.021);
        let (id, volume) = match event.kind {
            Effect::Blast => (Sound::Boom, 0.87 / (1. + dist * dist * 0.0016)),
            Effect::Launch => (Sound::Boom, gain),
            Effect::Fuse => (Sound::Fuse, gain),
            Effect::Arrow => (Sound::Snap, gain),
            Effect::Mine | Effect::Place => (Sound::Rock, gain),
            Effect::Save | Effect::Pour | Effect::Foam => (Sound::Splash, gain),
            Effect::Impact | Effect::Damage => (Sound::Thump, gain),
            Effect::DiveHit(_) if event.actor == g.local => (Sound::Clang, 0.26),
            Effect::Swing => (Sound::Swing, gain),
            Effect::Iron => (Sound::Clang, gain * 0.7),
            Effect::Craft(_) if event.actor == g.local => (Sound::Clang, 0.24),
            Effect::Parry | Effect::Shatter => (Sound::Clang, gain),
            Effect::Steal | Effect::Capture | Effect::Win => (Sound::Signal, 0.42),
            Effect::Spring | Effect::Respawn => (Sound::Spring, gain),
            Effect::Breach
                if g.game.state.holes[event.actor % 2] == 1
                    && alarm.is_none_or(|t| g.running_time - t > 3.) =>
            {
                *alarm = Some(g.running_time);
                (Sound::Signal, 0.23)
            }
            _ => continue,
        };
        let speed = 0.93 + (g.game.state.tick % 7) as f32 * 0.02;
        sound(id, volume, speed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_effects_are_playable_pcm() {
        use bevy::audio::Decodable;
        for sound in SAMPLES {
            let source = synth(sound);
            assert!(source.decoder().count() > 1000);
        }
    }
}
