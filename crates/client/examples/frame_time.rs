//! Run with --play --map summit --ticks 30 --mute. Uses the scripted capture
//! scene to keep simulation, input and window size identical across runs.
use bevy::{app::TaskPoolOptions, prelude::*, window::PresentMode, winit::WinitSettings};
use std::time::Instant;

fn main() {
    // One worker each for IO, async compute and compute. This does not pin OS threads.
    TaskPoolOptions::with_num_threads(3).create_default_pools();
    let mut options = farsiege::Options::parse();
    // The example replaces the screenshot writer with the timing system.
    options.screenshot = Some(String::new());
    let mut app = farsiege::build_app(options);
    let world = app.world_mut();
    let mut window = world.query::<&mut Window>().single_mut(world).unwrap();
    window.present_mode = PresentMode::AutoNoVsync;
    app.insert_resource(WinitSettings::continuous()).add_systems(Last, measure).run();
}

fn measure(mut last: Local<Option<Instant>>, mut times: Local<Vec<f64>>, mut exit: MessageWriter<AppExit>) {
    let now = Instant::now();
    let Some(previous) = last.replace(now) else { return };
    times.push((now - previous).as_secs_f64() * 1000.);
    const WARMUP: usize = 120;
    const COUNT: usize = 300;
    if times.len() == WARMUP + COUNT {
        let samples = &mut times[WARMUP..];
        samples.sort_by(f64::total_cmp);
        println!(
            "{COUNT} frames: mean {:.3} ms, median {:.3} ms, p95 {:.3} ms",
            samples.iter().sum::<f64>() / COUNT as f64,
            samples[(COUNT - 1) / 2],
            samples[(COUNT - 1) * 95 / 100],
        );
        exit.write(AppExit::Success);
    }
}
