//! Single-threaded replay. Wall-clock timings are diagnostic, never CI thresholds.
use super::{Pending, decode};
use crate::{
    models,
    session::{Options, Page, Session},
    tiles::Batch,
};
use bevy::{asset::RenderAssetUsages, prelude::*};
use rift_arena::{
    Arena, Game, Mode,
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
    let mut terrain = Terrain::on_map(Mode::Flag, arena);
    let mut tick = 0;
    let mut samples = Vec::new();
    for delivery in packets.chunks(burst) {
        let start = Instant::now();
        for packet in delivery {
            let (frame, reply) = decode(&mut decoder, packet, arena, Mode::Flag).unwrap();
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
        session.game = Game::on_map(Mode::Flag, arena);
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
            let meshes = [Some(actors.finish()), fixed.update(&session).map(Batch::finish)];
            let built = start.elapsed();
            // Mirror Bevy's two asset extraction paths before interleaving vertex data.
            let start = Instant::now();
            let mut uploaded = 0;
            for mut mesh in meshes.into_iter().flatten() {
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
