//! Single-threaded codec benchmark. Use --release and run without other builds.
use super::*;
use rift_arena::BotSkill;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Timings(Vec<Duration>);

impl Timings {
    fn measure<T>(&mut self, f: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let value = f();
        self.0.push(start.elapsed());
        value
    }

    fn report(&mut self, label: &str) {
        self.0.sort_unstable();
        let mean = self.0.iter().sum::<Duration>().as_secs_f64() * 1e6 / self.0.len() as f64;
        let p95 = self.0[(self.0.len() - 1) * 95 / 100].as_secs_f64() * 1e6;
        println!("    {label}: {mean:.2} us mean, {p95:.2} us p95");
    }
}

#[test]
#[ignore = "cargo test --release -p rift-room traffic -- --ignored --nocapture"]
fn snapshot_budget() {
    for (arena, skill) in [
        (Arena::Sunvault, BotSkill::Normal),
        (Arena::Highlands, BotSkill::Normal),
        (Arena::Summit, BotSkill::Normal),
        (Arena::Summit, BotSkill::Off),
    ] {
        let mut room = Room::new(Mode::Flag, arena);
        room.game = room.game.with_skill(skill);
        let seat = room.join().unwrap();
        room.choose(seat, TeamChoice::Tide);
        let welcome = room.snapshot(Some(seat));
        room.send(welcome);
        let mut decoder = wire::Decoder::default();
        decoder.decode(&room.output).unwrap();
        let mut raw = Vec::new();
        println!("{arena:?} {skill:?}, welcome {} bytes", room.output.len());

        let mut seq = 0;
        let mut old = Vec::new();
        for (phase, seconds) in [("countdown", 10), ("match", 30)] {
            let count = seconds * HZ / 2;
            let (mut original, mut plain, mut compressed, mut upstream) = (0, 0, 0, 0);
            let mut timings: [Timings; 6] = std::array::from_fn(|_| Timings::default());
            for _ in 0..count {
                for _ in 0..2 {
                    seq += 1;
                    let input = Input { seq, yaw: (seq as f32 * 0.01).sin(), ..Input::default() };
                    let bytes = serde_json::to_vec(&input).unwrap();
                    upstream += bytes.len();
                    room.input[..bytes.len()].copy_from_slice(&bytes);
                    assert!(room.handle(seat, bytes.len()));
                    room.step();
                }
                // Compare exactly the same simulation snapshot. Exclude simulation and assertions.
                let frame = room.snapshot(None);
                old.clear();
                timings[0].measure(|| serde_json::to_writer(&mut old, &frame).unwrap());
                let mut baseline: Frame = timings[1].measure(|| serde_json::from_slice(&old).unwrap());
                timings[2].measure(|| room.encode(frame));
                timings[3].measure(|| wire::compress(&room.raw, &mut room.output));
                timings[4].measure(|| wire::inflate(&room.output, &mut raw).unwrap());
                let restored =
                    timings[5].measure(|| decoder.apply(wire::Packet::read(&raw).unwrap()).unwrap());
                assert_eq!(raw, room.raw);
                let state = &restored.state;
                for (p, actual) in state.players.iter().zip(&mut baseline.state.players) {
                    if p.bot
                        && p.alive()
                        && !p.vacant
                        && !state.carrying(p.id)
                        && !state.tick.is_multiple_of(6)
                        && state.ended.is_none()
                    {
                        assert!(p.pos.distance(actual.pos) <= 0.1);
                        actual.pos = p.pos;
                        actual.vel = p.vel;
                    }
                }
                assert_eq!(serde_json::to_vec(&baseline).unwrap(), serde_json::to_vec(&restored).unwrap());
                original += old.len();
                plain += raw.len();
                compressed += room.output.len();
            }
            println!(
                "  {phase}: {} B/s full JSON, {} B/s patches, {} B/s v17, {} B/s inputs + acks",
                original / seconds as usize,
                plain / seconds as usize,
                compressed / seconds as usize,
                (upstream + count as usize * 3) / seconds as usize
            );
            for (sample, label) in timings.iter_mut().zip([
                "full JSON write",
                "full JSON read",
                "v17 write",
                "compress",
                "inflate",
                "v17 read + apply",
            ]) {
                sample.report(label);
            }
        }
    }
}

mod bots;
mod codecs;
