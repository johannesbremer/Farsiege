//! Exercise the real compressed wire format after joining a running match.
use super::{Room, Timings};
use rift_arena::{Arena, HZ, Input, Mode, TeamChoice, wire};

#[test]
#[ignore = "cargo test --locked --release -p rift-room bot_prediction -- --ignored --nocapture"]
fn bot_prediction() {
    for arena in [Arena::Sunvault, Arena::Summit] {
        let mut room = Room::new(Mode::Flag, arena);
        let seat = room.join().unwrap();
        room.choose(seat, TeamChoice::Tide);
        let human = room.game.state.seats[seat].unwrap().player.unwrap();
        room.game.state.countdown = 0;
        for _ in 0..10 * HZ {
            room.step();
        }
        room.snapshot(None);
        let hello = room.snapshot(Some(seat));
        room.send(hello);
        let mut decoder = wire::Decoder::default();
        decoder.decode(&room.output).unwrap();
        let mut raw = Vec::new();
        let mut timings: [Timings; 4] = std::array::from_fn(|_| Timings::default());
        let mut errors = Vec::new();
        let mut bytes = 0;
        const SECONDS: u32 = 30;
        for seq in 1..=SECONDS * HZ {
            let input = Input { seq, yaw: (seq as f32 * 0.01).sin(), ..Input::default() };
            assert!(room.game.input(human, input));
            room.step();
            if seq % 2 != 0 {
                continue;
            }
            let frame = room.snapshot(None);
            timings[0].measure(|| room.encode(frame));
            timings[1].measure(|| wire::compress(&room.raw, &mut room.output));
            bytes += room.output.len();
            timings[2].measure(|| wire::inflate(&room.output, &mut raw).unwrap());
            let restored = timings[3].measure(|| decoder.apply(wire::Packet::read(&raw).unwrap()).unwrap());
            for (p, actual) in restored.state.players.iter().zip(&room.game.state.players) {
                if p.bot && p.alive() && seq % 6 != 0 && !restored.state.carrying(p.id) {
                    let error = actual.pos.distance(p.pos);
                    assert!(error <= 0.1);
                    errors.push(error);
                } else {
                    assert_eq!((p.pos, p.vel), (actual.pos, actual.vel));
                }
            }
        }
        errors.sort_by(f32::total_cmp);
        println!(
            "{arena:?} {} slots, {} B/s, position error p95 {:.5}, max {:.5} ({} samples)",
            arena.slots(),
            bytes / SECONDS as usize,
            errors[(errors.len() - 1) * 95 / 100],
            errors.last().unwrap(),
            errors.len()
        );
        for (sample, label) in timings.iter_mut().zip(["write", "compress", "inflate", "read + apply"]) {
            sample.report(label);
        }
    }
}
