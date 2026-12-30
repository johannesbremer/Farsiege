//! CPU frame construction without a window, graphics driver or vsync.
use super::{Kind, Options, Session, simulate};
use crate::{hud, scene};
use bevy::{asset::RenderAssetUsages, prelude::*};
use rift_arena::{Arena, HZ};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

fn pack(mut events: MessageReader<AssetEvent<Mesh>>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut packed = 0;
    for event in events.read() {
        let (AssetEvent::Added { id } | AssetEvent::Modified { id }) = event else { continue };
        let Some(mesh) = meshes.get_mut_untracked(*id) else { continue };
        let extracted = if mesh.asset_usage == RenderAssetUsages::RENDER_WORLD {
            let Ok(data) = mesh.take_gpu_data() else { continue };
            data
        } else {
            mesh.clone()
        };
        black_box(extracted.create_packed_vertex_buffer_data());
        black_box(extracted.get_index_buffer_bytes());
        packed += 1;
    }
    assert!(packed >= 4);
}

fn measure(arena: Arena, minute: u32) {
    let opts = Options { arena, start: Some(Kind::Bots), ticks: minute * 60 * HZ, ..default() };
    let game = Session::new(&opts);
    let mut app = App::new();
    app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<Font>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Time>()
        .init_resource::<Time<Real>>()
        .init_resource::<hud::Hotspots>()
        .insert_resource(game)
        .insert_resource(opts)
        .add_systems(Startup, (scene::init, hud::init))
        .add_systems(Update, (simulate, scene::rebuild, scene::camera, scene::draw, hud::draw).chain())
        .add_systems(Last, pack);
    app.world_mut().spawn(Window::default());
    let dt = Duration::from_secs_f64(1. / 60.);
    const N: usize = 10800;
    let mut samples = Vec::with_capacity(N);
    for i in 0..N + 120 {
        app.world_mut().resource_mut::<Time>().advance_by(dt);
        app.world_mut().resource_mut::<Time<Real>>().advance_by(dt);
        let start = Instant::now();
        app.update();
        let elapsed = start.elapsed();
        if i >= 120 {
            samples.push((elapsed, i));
        }
    }
    let s = &app.world().resource::<Session>().game.state;
    assert_eq!(s.round, 1, "a rematch would invalidate the late-game sample");
    assert_eq!(s.tick, minute * 60 * HZ + (N as u32 + 120) / 2);
    samples.sort_unstable();
    let ms = |permille: usize| samples[(N * permille).div_ceil(1000) - 1].0.as_secs_f64() * 1000.;
    println!(
        "{arena:?} minute={minute} round={} tick={} n={N} p99={:.3} p99.9={:.3} max={:.3} ms worst_frame={}",
        s.round,
        s.tick,
        ms(990),
        ms(999),
        ms(1000),
        samples[N - 1].1
    );
}

#[test]
#[ignore = "CPU frame timings: run in release with --ignored --nocapture --test-threads=1"]
fn frame_tails_fjord() {
    for minute in [0, 45] {
        measure(Arena::Fjord, minute);
    }
}

#[test]
#[ignore = "CPU frame timings: run in release with --ignored --nocapture --test-threads=1"]
fn frame_tails_summit() {
    for minute in [0, 45] {
        measure(Arena::Summit, minute);
    }
}
