//! Single-threaded replay. Wall-clock timings are diagnostic, never CI thresholds.
use super::{Pending, decode};
use crate::{
    models,
    session::{Options, Page, Session},
    tiles::Batch,
};
use bevy::{asset::RenderAssetUsages, prelude::*};
use rift_arena::{
    Arena, Game,
    world::{Block, Terrain},
};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

fn report(label: &str, mut samples: Vec<Duration>) {
    samples.sort_unstable();
    let micros = |p: usize| samples[(samples.len() - 1) * p / 100].as_secs_f64() * 1e6;
    println!("{label}: median {:.1} us, p95 {:.1} us", micros(50), micros(95));
}

fn replay(packets: &[Vec<u8>], arena: Arena, burst: usize, expected: &Game) {
    let mut pending = Pending::default();
    let mut decoder = super::wire::Decoder::default();
    let mut terrain = Terrain::on_map(arena);
    let mut tick = 0;
    let mut samples = Vec::new();
    for delivery in packets.chunks(burst) {
        let start = Instant::now();
        for packet in delivery {
            let (frame, reply) = decode(&mut decoder, packet, arena).unwrap();
            assert_eq!(reply, "ack");
            pending.push(frame.unwrap());
        }
        let frame = pending.take().unwrap().unwrap();
        assert!(frame.state.tick > tick);
        tick = frame.state.tick;
        for edit in frame.edits {
            terrain.apply(edit);
        }
        terrain.take_edits();
        samples.push(start.elapsed());
    }
    assert_eq!(tick, expected.state.tick);
    assert_eq!(terrain.patch(), expected.terrain.patch());
    report(&format!("receive {burst} snapshot(s)"), samples);
}

#[test]
#[ignore = "timing benchmark: run with --ignored --nocapture --test-threads=1"]
fn client_replay() {
    for arena in [Arena::Sunvault, Arena::Summit] {
        let mut session = Session::new(&Options::default());
        session.game = Game::on_map(arena);
        session.arena = arena;
        session.page = Page::Play;
        let mut encoder = super::wire::Encoder::default();
        let mut packets = Vec::new();
        let mut simulation = Vec::new();
        let mut fixed = models::StaticActors::default();
        let mut geometry = Vec::new();
        let mut packing = Vec::new();
        let mut bytes = 0;
        // Two seconds of warmup, then eight seconds at 30 ticks and 15 snapshots per second.
        for tick in 1..=300 {
            let start = Instant::now();
            session.game.step();
            let elapsed = start.elapsed();
            if tick > 60 {
                simulation.push(elapsed);
            }
            for p in &session.game.state.players {
                session.view[p.id] = p.pos;
            }
            let start = Instant::now();
            let mut actors = Batch::default();
            models::actors(&mut actors, &session, tick as f32 * rift_arena::DT);
            let meshes = std::iter::once(actors.finish())
                .chain(fixed.update(&session).map(|(_, b)| b.finish()))
                .collect::<Vec<_>>();
            let built = start.elapsed();
            // Mirror Bevy's two asset extraction paths before interleaving vertex data.
            let start = Instant::now();
            let mut uploaded = 0;
            for mut mesh in meshes {
                let extracted = if mesh.asset_usage == RenderAssetUsages::RENDER_WORLD {
                    mesh.take_gpu_data().unwrap()
                } else {
                    mesh.clone()
                };
                let data = black_box(extracted.create_packed_vertex_buffer_data());
                uploaded += data.len() + extracted.get_index_buffer_bytes().unwrap().len();
            }
            if tick > 60 {
                packing.push(start.elapsed());
                geometry.push(built);
                bytes += uploaded;
            }
            if tick % 2 == 0 {
                // Repeated writes must survive ordered WebSocket bursts.
                let block = if tick % 4 == 0 { Block::Tide } else { Block::Flare };
                session.game.terrain.set(ivec3(0, 24, 0), block);
                let mut frame = session.game.frame();
                if packets.is_empty() {
                    frame.seat = Some(0);
                }
                let packet = encoder.packet(frame);
                let mut raw = Vec::new();
                packet.write(&mut raw);
                let mut bytes = Vec::new();
                super::wire::compress(&raw, &mut bytes);
                packets.push(bytes);
            }
        }
        println!("{arena:?} ({} players), {} actor bytes/frame", arena.slots(), bytes / geometry.len());
        report("simulation tick", simulation);
        report("actor geometry", geometry);
        report("extract + pack", packing);
        replay(&packets, arena, 1, &session.game);
        replay(&packets, arena, 6, &session.game);
    }
}

// A minute of embedded arrows on Summit. Replace one arrow per simulated
// tick and include extraction and packing, just as in client_replay.
#[test]
#[ignore = "timing benchmark: run with --ignored --nocapture --test-threads=1"]
fn embedded_arrows() {
    use rift_arena::{Shot, ShotKind};
    for count in [16, 1100] {
        let mut g = Session::new(&Options::default());
        g.game = Game::on_map(Arena::Summit);
        let mut fixed = models::StaticActors::default();
        let make = |id: u32| Shot {
            id,
            owner: id as usize % 128,
            kind: ShotKind::Embedded,
            pos: vec3((id % 100) as f32, 12., (id / 100) as f32),
            vel: Vec3::NEG_Y,
            fuse: 1800,
        };
        g.game.state.shots = (0..count).map(make).collect();
        let mut samples = Vec::new();
        let mut idle = Vec::new();
        let mut bytes = 0;
        for i in 0..220 {
            g.game.state.shots.remove(0);
            g.game.state.shots.push(make(count + i));
            let start = Instant::now();
            let mut uploaded = 0;
            for (_, batch) in fixed.update(&g) {
                let mesh = batch.finish().take_gpu_data().unwrap();
                uploaded += black_box(mesh.create_packed_vertex_buffer_data()).len()
                    + mesh.get_index_buffer_bytes().unwrap().len();
            }
            if i >= 20 {
                samples.push(start.elapsed());
                bytes += uploaded;
            }
            let start = Instant::now();
            assert!(fixed.update(&g).next().is_none());
            idle.push(start.elapsed());
        }
        println!("{count} arrows, {} bytes/change", bytes / samples.len());
        report("replace + pack", samples);
        report("unchanged", idle);
    }
}

#[test]
#[ignore = "timing benchmark: run with --ignored --nocapture --test-threads=1"]
fn summit_after_warmup() {
    let mut g = Session::new(&Options::default());
    g.game = Game::on_map(Arena::Summit);
    g.game.join().unwrap();
    g.page = Page::Play;
    g.arena = Arena::Summit;
    let mut fixed = models::StaticActors::default();
    let mut samples = Vec::new();
    let mut bytes = 0;
    let mut updates = 0;
    // Let arrows reach their one-minute lifetime before measuring ten seconds.
    for tick in 1..=2400 {
        g.game.step();
        g.game.take_events();
        g.game.terrain.take_edits();
        if tick < 2100 {
            continue;
        }
        let start = Instant::now();
        for (_, batch) in fixed.update(&g) {
            let mesh = batch.finish().take_gpu_data().unwrap();
            let size = black_box(mesh.create_packed_vertex_buffer_data()).len()
                + mesh.get_index_buffer_bytes().unwrap().len();
            if tick > 2100 {
                bytes += size;
                updates += 1;
            }
        }
        if tick > 2100 {
            samples.push(start.elapsed());
        }
    }
    println!("Summit steady state: {} bytes/s, {} mesh updates", bytes / 10, updates);
    report("fixed geometry + pack per tick", samples);
}
