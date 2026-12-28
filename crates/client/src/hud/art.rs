//! Pixel sprites shared between the game HUD and the native app icon builder.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Blade,
    Axe,
    Bow,
    Brick,
    Bucket,
    Bomb,
    Ladder,
    Stair,
    Button,
    Gun,
    Iron,
    Plate,
    IronBlade,
    IronAxe,
    Core,
    Flag,
    Logo,
    Play,
    Heart,
    HalfHeart,
    EmptyHeart,
    Shield,
    Sound,
    Mute,
    Marker,
    Shade,
    Fade,
    EmptyBucket,
}

pub const ICONS: [Icon; 28] = [
    Icon::Blade,
    Icon::Axe,
    Icon::Bow,
    Icon::Brick,
    Icon::Bucket,
    Icon::Bomb,
    Icon::Ladder,
    Icon::Stair,
    Icon::Button,
    Icon::Gun,
    Icon::Iron,
    Icon::Plate,
    Icon::IronBlade,
    Icon::IronAxe,
    Icon::Core,
    Icon::Flag,
    Icon::Logo,
    Icon::Play,
    Icon::Heart,
    Icon::HalfHeart,
    Icon::EmptyHeart,
    Icon::Shield,
    Icon::Sound,
    Icon::Mute,
    Icon::Marker,
    Icon::Shade,
    Icon::Fade,
    Icon::EmptyBucket,
];

const GOLD: u32 = 0xffc550;
const LIGHT: u32 = 0xfff1b3;
const BRONZE: u32 = 0xc36a31;
const INK: u32 = 0x112036;
const BLUE: u32 = 0x278bb8;
const TEAL: u32 = 0x36e0e0;
const ICE: u32 = 0xe7fbff;
const DARK: u32 = 0x365679;

struct Sprite(Vec<u8>);
impl Sprite {
    fn pixel(&mut self, x: i32, y: i32, c: u32) {
        if !(0..32).contains(&x) || !(0..32).contains(&y) {
            return;
        }
        let i = (y * 32 + x) as usize * 4;
        self.0[i..i + 4].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]);
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for j in y..y + h {
            for i in x..x + w {
                self.pixel(i, j, c);
            }
        }
    }
    fn line(&mut self, a: (i32, i32), b: (i32, i32), width: i32, c: u32) {
        let steps = (a.0 - b.0).abs().max((a.1 - b.1).abs()).max(1);
        for i in 0..=steps {
            self.rect(
                a.0 + (b.0 - a.0) * i / steps - width / 2,
                a.1 + (b.1 - a.1) * i / steps - width / 2,
                width,
                width,
                c,
            );
        }
    }
    fn diamond(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for j in -h..=h {
            let d = w * (h - j.abs()) / h;
            self.rect(x - d, y + j, 2 * d + 1, 1, c);
        }
    }
    fn outline(&mut self) {
        let original = self.0.clone();
        for x in 1..31 {
            for y in 1..31 {
                let i = (y * 32 + x) as usize;
                if original[i * 4 + 3] == 0
                    && [i - 1, i + 1, i - 32, i + 32].into_iter().any(|k| original[k * 4 + 3] > 0)
                {
                    self.pixel(x, y, INK);
                }
            }
        }
    }
}

pub fn rgba(icon: Icon) -> (u32, u32, Vec<u8>) {
    if matches!(icon, Icon::Shade | Icon::Fade) {
        let mut pixels_data = Vec::new();
        for i in 0..256 {
            let t = i as f32 / 255.;
            let a = if icon == Icon::Shade {
                0.99 - 0.99 * ((t - 0.45) / 0.55).clamp(0., 1.).powf(1.65)
            } else {
                t.powf(1.7) * 0.73
            };
            pixels_data.extend([7, 17, 34, (a * 255.) as u8]);
        }
        let (w, h) = if icon == Icon::Shade { (256, 1) } else { (1, 256) };
        return (w, h, pixels_data);
    }
    let mut s = Sprite(vec![0; 32 * 32 * 4]);
    match icon {
        Icon::Blade => {
            s.line((5, 26), (12, 19), 4, BRONZE);
            s.line((12, 19), (24, 7), 6, BLUE);
            s.line((11, 18), (26, 3), 3, ICE);
            s.line((14, 19), (27, 6), 2, TEAL);
            s.line((5, 15), (16, 26), 3, GOLD);
            s.diamond(11, 20, 3, 3, LIGHT);
            s.diamond(5, 27, 2, 2, GOLD);
        }
        Icon::Axe => {
            s.line((5, 27), (24, 6), 4, BRONZE);
            s.line((5, 26), (22, 7), 1, GOLD);
            s.line((12, 5), (26, 19), 6, DARK);
            s.line((15, 5), (27, 17), 4, BLUE);
            s.line((18, 3), (29, 14), 3, ICE);
            s.diamond(20, 11, 3, 3, GOLD);
        }
        Icon::Bow => {
            s.line((5, 4), (27, 26), 1, ICE);
            s.line((5, 5), (6, 16), 3, BRONZE);
            s.line((6, 16), (15, 25), 4, GOLD);
            s.line((16, 25), (27, 26), 3, BRONZE);
            s.line((4, 26), (24, 6), 2, LIGHT);
            s.rect(21, 4, 6, 6, ICE);
            s.rect(26, 3, 2, 2, BLUE);
        }
        Icon::Brick => {
            for x in 0..24 {
                let u = (x - 12i32).abs() / 2;
                s.rect(x + 4, 10 + 6 - u, 1, 13, if x < 12 { 0x14b8cf } else { 0x2577ad });
                s.rect(x + 4, 4 + u, 1, 12 - u * 2, 0x84f6ec);
                for y in [12, 21] {
                    s.pixel(x + 4, y + 6 - u, GOLD);
                }
            }
            s.diamond(10, 21, 3, 3, ICE);
        }
        Icon::Bucket | Icon::EmptyBucket => {
            s.line((7, 13), (10, 5), 2, GOLD);
            s.line((10, 5), (21, 5), 2, GOLD);
            s.line((21, 5), (24, 13), 2, GOLD);
            s.rect(7, 14, 18, 11, DARK);
            s.rect(9, 24, 14, 4, GOLD);
            s.rect(10, 16, 4, 9, 0xa0bdd7);
            s.rect(5, 11, 22, 6, ICE);
            if icon == Icon::Bucket {
                s.rect(7, 11, 18, 5, TEAL);
                s.rect(9, 12, 8, 2, ICE);
                s.rect(16, 15, 7, 6, BLUE);
                s.rect(17, 15, 4, 8, TEAL);
            } else {
                s.rect(7, 11, 18, 4, 0x101827);
            }
        }
        Icon::Bomb => {
            s.rect(5, 9, 22, 19, 0xc53337);
            for x in [6, 12, 18, 24] {
                s.rect(x, 9, 2, 19, 0xff654b);
            }
            s.rect(4, 15, 24, 7, GOLD);
            s.rect(13, 7, 6, 3, DARK);
            s.line((16, 7), (20, 4), 2, LIGHT);
            s.diamond(21, 4, 3, 3, GOLD);
            s.diamond(16, 18, 3, 3, INK);
        }
        Icon::Gun => {
            s.line((7, 20), (24, 9), 9, DARK);
            s.line((7, 17), (24, 6), 2, 0x89b4c8);
            for x in [7, 20, 23] {
                s.line((x, 21 - x * 2 / 3 - 2), (x + 5, 21 - x * 2 / 3 + 5), 2, GOLD);
            }
            s.rect(5, 22, 19, 4, BRONZE);
            s.diamond(11, 23, 6, 6, INK);
            s.diamond(11, 23, 4, 4, GOLD);
            s.diamond(11, 23, 2, 2, BRONZE);
        }
        Icon::Iron => {
            for x in 3..29 {
                let u = (x - 16i32).abs();
                let y = 7 + u / 2;
                let b = 21 - u / 2;
                s.rect(x, y, 1, b - y + 1, 0xbed8e6);
                s.rect(x, b, 1, 6, if x < 16 { 0x7394af } else { 0x46617f });
                if x < 16 {
                    s.pixel(x, b, ICE);
                } else {
                    s.pixel(x, y, ICE);
                }
            }
            s.line((8, 14), (17, 10), 2, ICE);
            s.line((21, 14), (16, 16), 1, ICE);
        }
        Icon::Plate => {
            for x in 3..29 {
                let a = (x - 16i32).abs();
                let y = if a < 5 { 10 - a / 2 } else { 4 + (a - 6).abs() / 3 };
                let base = if a >= 9 { 15 } else { 27 - a / 3 };
                s.rect(x, y, 1, base - y, if x < 16 { 0xbcd8e9 } else { 0x87a9c5 });
                s.rect(x, y, 1, 2, ICE);
                s.rect(x, base - 3, 1, 3, if a >= 9 { BLUE } else { DARK });
                s.pixel(x, base - 2, if a >= 9 { TEAL } else { 0x80a1c4 });
            }
            s.line((7, 7), (9, 15), 2, DARK);
            s.line((24, 7), (22, 15), 2, DARK);
            s.diamond(16, 16, 5, 6, DARK);
            s.diamond(16, 16, 4, 5, GOLD);
            s.diamond(16, 15, 2, 3, LIGHT);
            s.line((5, 10), (6, 9), 2, LIGHT);
        }
        Icon::IronBlade => {
            s.line((5, 26), (12, 19), 4, BRONZE);
            s.line((12, 19), (23, 8), 8, 0x7999b9);
            s.line((13, 17), (26, 4), 5, 0xc3dce9);
            s.line((11, 16), (24, 3), 2, ICE);
            s.line((15, 20), (28, 7), 2, ICE);
            s.line((16, 15), (22, 9), 2, DARK);
            s.line((5, 13), (18, 26), 3, GOLD);
            s.line((5, 13), (9, 13), 2, LIGHT);
            s.line((18, 22), (18, 26), 2, LIGHT);
            s.diamond(12, 19, 3, 3, LIGHT);
            s.diamond(5, 27, 2, 2, GOLD);
        }
        Icon::IronAxe => {
            s.line((5, 27), (24, 6), 4, BRONZE);
            s.line((5, 26), (22, 7), 1, GOLD);
            s.line((10, 4), (26, 20), 5, 0x7999b9);
            s.line((17, 5), (26, 14), 7, 0xb9d2e7);
            s.line((17, 3), (29, 15), 3, ICE);
            s.line((13, 4), (19, 10), 3, DARK);
            s.diamond(19, 11, 3, 3, GOLD);
            s.diamond(19, 11, 1, 1, LIGHT);
        }
        Icon::Ladder => {
            for y in [6, 12, 18, 24] {
                let x = 6 + (26 - y) / 4;
                s.rect(x, y, 15, 3, BRONZE);
                s.rect(x, y, 15, 1, LIGHT);
            }
            for x in [5, 20] {
                s.line((x, 28), (x + 6, 4), 4, 0x964934);
                s.line((x - 1, 28), (x + 5, 4), 2, 0xe9a258);
                for y in [6, 24] {
                    s.rect(x + (28 - y) / 4 - 2, y, 4, 3, GOLD);
                    s.pixel(x + (28 - y) / 4 - 1, y + 1, LIGHT);
                }
            }
        }
        Icon::Stair => {
            for i in 0..3 {
                let x = 3 + i * 6;
                let y = 19 - i * 6;
                for u in 0..13 {
                    let top = y + u / 3;
                    s.rect(x + u, top, 1, 6, if u < 7 { 0xd77d39 } else { 0x91452d });
                    s.rect(x + u, top - 2, 1, 3, GOLD);
                    s.pixel(x + u, top - 2, LIGHT);
                }
                s.rect(x + 2, y + 2, 2, 2, BRONZE);
            }
        }
        Icon::Button => {
            s.diamond(16, 20, 14, 8, DARK);
            s.diamond(16, 17, 14, 8, 0x8eacc3);
            s.diamond(16, 17, 11, 6, INK);
            s.rect(8, 13, 17, 6, BRONZE);
            s.diamond(16, 13, 9, 5, GOLD);
            s.line((13, 13), (17, 11), 2, LIGHT);
            s.pixel(16, 23, ICE);
        }
        Icon::Core => {
            s.diamond(16, 16, 14, 14, BRONZE);
            s.diamond(16, 15, 14, 14, GOLD);
            s.diamond(16, 15, 11, 11, INK);
            s.diamond(16, 15, 7, 10, BLUE);
            s.diamond(15, 13, 6, 8, TEAL);
            s.diamond(14, 11, 3, 5, ICE);
            for x in [4, 28] {
                s.diamond(x, 15, 2, 3, LIGHT);
            }
        }
        Icon::Flag => {
            s.rect(6, 4, 3, 25, BRONZE);
            s.rect(6, 4, 1, 25, LIGHT);
            s.diamond(7, 4, 2, 2, GOLD);
            for x in 9..29 {
                let y = if x < 16 {
                    5
                } else if x < 21 {
                    7
                } else {
                    8
                };
                let cut = if x >= 24 { x - 24 } else { 0 };
                s.rect(x, y + cut, 1, 13 - 2 * cut, if x < 17 { 0xff7954 } else { 0xe94a39 });
            }
            s.diamond(15, 11, 3, 4, ICE);
        }
        Icon::Logo => {
            for i in 0..2 {
                let sign = i * 2 - 1;
                for j in 0..3 {
                    let y = 7 + 5 * j;
                    let x = 16 + sign * (15 - 2 * j);
                    s.line((x, y), (16 + sign * 5, y + 5), 3, if j == 0 { LIGHT } else { GOLD });
                }
            }
            s.diamond(16, 15, 9, 14, INK);
            s.diamond(16, 15, 8, 13, GOLD);
            s.diamond(16, 15, 6, 10, INK);
            s.diamond(16, 15, 4, 7, BLUE);
            s.diamond(15, 13, 3, 5, TEAL);
            s.diamond(15, 11, 1, 3, ICE);
        }
        Icon::Play => {
            for i in 0..20 {
                let h = (19 - i) * 2 / 3;
                s.rect(7 + i, 16 - h, 1, 2 * h + 1, INK);
            }
        }
        Icon::Heart | Icon::HalfHeart | Icon::EmptyHeart => {
            s.diamond(10, 12, 8, 8, 0xff7466);
            s.diamond(22, 12, 8, 8, 0xff7466);
            s.diamond(16, 16, 12, 12, 0xff575a);
            s.rect(7, 8, 4, 3, 0xffdfc5);
            for (i, pixel) in s.0.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                if pixel[3] != 0 && (icon == Icon::EmptyHeart || (icon == Icon::HalfHeart && i % 32 >= 16)) {
                    pixel[..3].copy_from_slice(&[78, 87, 108]);
                }
            }
        }
        Icon::Shield => {
            s.rect(5, 5, 22, 13, GOLD);
            s.diamond(16, 17, 11, 12, GOLD);
            s.rect(8, 8, 16, 10, BLUE);
            s.diamond(16, 17, 8, 8, BLUE);
            s.diamond(16, 15, 4, 6, LIGHT);
        }
        Icon::Mute | Icon::Sound => {
            s.rect(3, 12, 8, 9, ICE);
            for x in 7..16 {
                s.rect(x, 12 - (x - 7), 1, 9 + 2 * (x - 7), ICE);
            }
            if icon == Icon::Mute {
                s.line((20, 12), (28, 20), 2, GOLD);
                s.line((20, 20), (28, 12), 2, GOLD);
            } else {
                for (x, y) in [(20, 11), (24, 7)] {
                    s.line((x, y), (x + 3, 16), 2, ICE);
                    s.line((x + 3, 16), (x, 32 - y), 2, ICE);
                }
            }
        }
        Icon::Marker => {
            s.diamond(16, 16, 12, 14, 0xffffff);
            s.diamond(16, 15, 8, 10, INK);
            s.diamond(16, 15, 4, 5, 0xffffff);
        }
        Icon::Shade | Icon::Fade => unreachable!(),
    }
    if (icon as u8) < (Icon::Logo as u8) {
        s.outline();
    }
    (32, 32, s.0)
}
