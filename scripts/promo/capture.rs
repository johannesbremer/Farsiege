use super::*;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    io::Write,
    process::{Child, Command, Stdio},
};

#[derive(Resource, Default)]
struct Film {
    track: Vec<(u32, Vec3, Vec3, f32)>,
    next: usize,
    written: usize,
    encoder: Option<Child>,
    pending: BTreeMap<usize, Vec<u8>>,
}

pub(super) fn run(args: Options, path: OsString) {
    let track: Vec<_> = std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| {
            let mut fields = line.split_whitespace();
            let tick = fields.next().unwrap().parse().unwrap();
            let mut number = || fields.next().unwrap().parse().unwrap();
            (tick, vec3(number(), number(), number()), vec3(number(), number(), number()), number())
        })
        .collect();
    assert!(!track.is_empty());
    configure(args, true)
        .insert_resource(Film { track, ..default() })
        .add_systems(Update, (advance, scene::rebuild, scene::camera, scene::draw, capture).chain())
        .run();
}

// Simulation and camera advance together even when software rendering is slow.
fn advance(mut session: ResMut<Session>, film: Res<Film>) {
    let Some(&(tick, eye, aim, fov)) = film.track.get(film.next) else { return };
    let game = &mut *session;
    game.film_camera = Some((eye, aim, fov));
    game.running_time = film.next as f32 / 30.;
    game.events.clear();
    if game.game.state.tick > tick {
        game.game = rift_arena::Game::on_map(game.arena);
    }
    while game.game.state.tick < tick {
        game.game.step();
        game.game.terrain.take_edits();
        game.events = game.game.take_events();
    }
    for p in &game.game.state.players {
        game.view[p.id] = p.pos;
    }
}

fn capture(mut commands: Commands, count: Res<FrameCount>, mut film: ResMut<Film>, args: Res<Options>) {
    if count.0 < 45 || film.next >= film.track.len() {
        return;
    }
    let frame = film.next;
    film.next += 1;
    let file = args.screenshot.clone().unwrap();
    commands.spawn(Screenshot::primary_window()).observe(
        move |event: On<ScreenshotCaptured>, mut film: ResMut<Film>, mut exit: MessageWriter<AppExit>| {
            if film.encoder.is_none() {
                let format = format!("{:?}", event.image.texture_descriptor.format);
                eprintln!("FILM {file} {format} {:?}", event.image.size());
                assert_eq!(event.image.size(), UVec2::new(1920, 1080));
                let pix = if format.starts_with("Bgra") { "bgra" } else { "rgba" };
                let child = Command::new("ffmpeg")
                    .args([
                        "-hide_banner",
                        "-loglevel",
                        "error",
                        "-y",
                        "-f",
                        "rawvideo",
                        "-pix_fmt",
                        pix,
                        "-s",
                        "1920x1080",
                        "-framerate",
                        "30",
                        "-i",
                        "pipe:0",
                        "-an",
                        "-c:v",
                        "libx264",
                        "-preset",
                        "veryfast",
                        "-threads",
                        "5",
                        "-crf",
                        "15",
                        "-pix_fmt",
                        "yuv420p",
                        "-colorspace",
                        "bt709",
                        "-color_primaries",
                        "bt709",
                        "-color_trc",
                        "bt709",
                        "-vf",
                        "scale=out_color_matrix=bt709",
                        &file,
                    ])
                    .stdin(Stdio::piped())
                    .spawn()
                    .unwrap();
                film.encoder = Some(child);
            }
            let f = &mut *film;
            f.pending.insert(frame, event.image.data.as_ref().unwrap().clone());
            while let Some(bytes) = f.pending.remove(&f.written) {
                f.encoder.as_mut().unwrap().stdin.as_mut().unwrap().write_all(&bytes).unwrap();
                f.written += 1;
                if f.written.is_multiple_of(150) {
                    eprintln!("FRAME {file} {}", f.written);
                }
            }
            if f.written == f.track.len() {
                assert!(f.encoder.take().unwrap().wait().unwrap().success());
                eprintln!("DONE {file} {}", f.written);
                exit.write(AppExit::Success);
            }
        },
    );
}
