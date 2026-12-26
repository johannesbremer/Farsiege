//! Render a macOS iconset from the same crest used in the lobby.
#[path = "../src/hud/art.rs"]
mod art;

use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(env::args_os().nth(1).expect("Give an output .iconset directory"));
    fs::create_dir_all(&path)?;
    let icon = art::ICONS[art::Icon::Logo as usize];
    let (width, height, crest) = art::rgba(icon);
    for points in [16, 32, 128, 256, 512] {
        for scale in [1, 2] {
            let size = points * scale;
            let suffix = if scale == 1 { "" } else { "@2x" };
            let file = fs::File::create(path.join(format!("icon_{points}x{points}{suffix}.png")))?;
            let mut encoder = png::Encoder::new(file, size, size);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut image = Vec::with_capacity((size * size * 4) as usize);
            for y in 0..size {
                for x in 0..size {
                    let u = (x as f32 + 0.5) / size as f32;
                    let v = (y as f32 + 0.5) / size as f32;
                    let dx = ((u - 0.5).abs() - 0.24).max(0.);
                    let dy = ((v - 0.5).abs() - 0.24).max(0.);
                    let edge = 0.17 - dx.hypot(dy);
                    let a = (0.5 + edge * size as f32).clamp(0., 1.);
                    let shade = ((1. - v) * 28. + if edge < 0.008 { 21. } else { 0. }) as u8;
                    let mut pixel = [8 + shade / 2, 17 + shade, 35 + shade, (255. * a) as u8];
                    let i = (((u - 0.5) / 0.67 + 0.5) * width as f32).floor() as i32;
                    let j = (((v - 0.5) / 0.67 + 0.5) * height as f32).floor() as i32;
                    if (0..width as i32).contains(&i) && (0..height as i32).contains(&j) {
                        let k = ((j as u32 * width + i as u32) * 4) as usize;
                        if crest[k + 3] == 255 {
                            pixel.copy_from_slice(&crest[k..k + 4]);
                        }
                    }
                    image.extend_from_slice(&pixel);
                }
            }
            encoder.write_header()?.write_image_data(&image)?;
        }
    }
    Ok(())
}
