//! Run alone, single-threaded. Allocation counts include both ends of a snapshot.
use super::*;
use stats_alloc::{INSTRUMENTED_SYSTEM, StatsAlloc};
use std::alloc::System;

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

#[derive(Clone, Copy, Debug)]
enum Format {
    Full,
    JsonZlib,
    JsonSelective,
    Binary,
    BinarySelective,
    BinaryLz4,
    BinaryLz4Selective,
}

#[derive(Default)]
struct Trial {
    encoder: wire::Encoder,
    decoder: wire::Decoder,
    plain: Vec<u8>,
    compressed: Vec<u8>,
    inflated: Vec<u8>,
    bytes: usize,
    allocs: usize,
    send: Timings,
    receive: Timings,
}

impl Trial {
    fn sample(&mut self, frame: Frame, format: Format) -> Frame {
        use Format::*;
        let initial = ALLOC.stats();
        let start = Instant::now();
        self.plain.clear();
        let binary = !matches!(format, Full | JsonZlib | JsonSelective);
        if matches!(format, Full) {
            serde_json::to_writer(&mut self.plain, &frame).unwrap();
        } else {
            let packet = self.encoder.packet(frame);
            if binary {
                packet.write(&mut self.plain);
            } else {
                serde_json::to_writer(&mut self.plain, &packet).unwrap();
            }
        }
        let large = self.plain.len() >= 1536;
        let zlib = matches!(format, JsonZlib) || (large && matches!(format, JsonSelective | BinarySelective));
        let lz4 = matches!(format, BinaryLz4) || (large && matches!(format, BinaryLz4Selective));
        let payload = if zlib {
            self.compressed = miniz_oxide::deflate::compress_to_vec_zlib(&self.plain, 1);
            &self.compressed[..]
        } else if lz4 {
            wire::compress(&self.plain, &mut self.compressed);
            &self.compressed[..]
        } else {
            &self.plain[..]
        };
        let sent = Instant::now();
        self.bytes += payload.len()
            + usize::from(matches!(format, JsonSelective | BinarySelective | BinaryLz4Selective));
        let data = if zlib {
            self.inflated =
                miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(payload, wire::MAX_BYTES).unwrap();
            &self.inflated[..]
        } else if lz4 {
            wire::inflate(payload, &mut self.inflated).unwrap();
            &self.inflated[..]
        } else {
            payload
        };
        let restored = if matches!(format, Full) {
            serde_json::from_slice(data).unwrap()
        } else {
            let packet = if binary {
                wire::Packet::read(data).unwrap()
            } else {
                serde_json::from_slice(data).unwrap()
            };
            self.decoder.apply(packet).unwrap()
        };
        let received = sent.elapsed();
        let diff = ALLOC.stats() - initial;
        self.allocs += diff.allocations + diff.reallocations;
        self.send.0.push(sent - start);
        self.receive.0.push(received);
        restored
    }
}

#[test]
#[ignore = "cargo test --release -p rift-room codec_matrix -- --ignored --nocapture --test-threads=1"]
fn codec_matrix() {
    use Format::*;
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
        let human = room.game.state.seats[seat].unwrap().player.unwrap();
        room.game.state.countdown = 0;
        let mut trials =
            [Full, JsonZlib, JsonSelective, Binary, BinarySelective, BinaryLz4, BinaryLz4Selective]
                .map(|f| (f, Trial::default()));
        let hello = room.snapshot(Some(seat));
        for (f, t) in &mut trials {
            t.sample(hello.clone(), *f);
            t.send.0.clear();
            t.receive.0.clear();
            t.bytes = 0;
            t.allocs = 0;
        }
        for seq in 1..=30 * HZ {
            assert!(
                room.game.input(human, Input { seq, yaw: (seq as f32 * 0.01).sin(), ..Input::default() })
            );
            room.step();
            if seq % 2 != 0 {
                continue;
            }
            let frame = room.snapshot(None);
            let mut reference = Vec::new();
            for (f, t) in &mut trials {
                let restored = t.sample(frame.clone(), *f);
                match f {
                    Full => assert_eq!(
                        serde_json::to_vec(&restored).unwrap(),
                        serde_json::to_vec(&frame).unwrap()
                    ),
                    JsonZlib => reference = serde_json::to_vec(&restored).unwrap(),
                    _ => assert_eq!(serde_json::to_vec(&restored).unwrap(), reference),
                }
            }
        }
        println!("{arena:?} {skill:?}");
        for (f, mut t) in trials {
            println!("{f:?} {} B/s {:.1} allocs", t.bytes / 30, t.allocs as f64 / t.send.0.len() as f64);
            t.send.report("send");
            t.receive.report("receive");
        }
    }
}
