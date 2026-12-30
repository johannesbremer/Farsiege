use super::*;
use rift_arena::{Item, key};

const RADIUS: f32 = 184.;
const OFFSET: f32 = 80.;
const HALF_WIDTH: f32 = RADIUS - OFFSET;

// The outer arc of each sector is centered partway out from the pad center.
fn rim_distance(along: f32, across: f32) -> f32 {
    HALF_WIDTH - (along - OFFSET).hypot(across)
}

// Draw one upward-facing sector and rotate it for the other three buttons.
pub(super) fn sector_image() -> Image {
    let (w, h) = (2 * HALF_WIDTH as u32, RADIUS as u32);
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let along = RADIUS - y as f32 - 0.5;
            let across = (x as f32 + 0.5 - HALF_WIDTH).abs();
            let seam = (along - across) * std::f32::consts::FRAC_1_SQRT_2 - 2.;
            let alpha = (rim_distance(along, across).min(seam) + 0.5).clamp(0., 1.);
            pixels.extend([255, 255, 255, (255. * alpha) as u8]);
        }
    }
    let mut image = crate::tiles::pixels(w, h, pixels);
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

pub(super) struct ActionPad {
    pub(super) center: Vec2,
    scale: f32,
    top: Action,
}

impl ActionPad {
    pub(super) fn at(&self, pos: Vec2) -> Option<Action> {
        let d = (pos - self.center) / self.scale;
        // Split the narrow visual seams between neighbors. Leave the outside free for aiming.
        let along = d.abs().max_element();
        let across = d.abs().min_element();
        if rim_distance(along, across) < 0. {
            return None;
        }
        Some(if d.y.abs() >= d.x.abs() {
            if d.y < 0. { self.top } else { Action::Crouch }
        } else if d.x < 0. {
            Action::Hold(key::JUMP)
        } else {
            Action::OpenCraft
        })
    }
}

pub(super) fn overlay(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    if !cfg!(target_arch = "wasm32")
        && (g.page == Page::Menu || g.name_dialog.is_some())
        && g.editing.is_some()
    {
        keyboard(ui, l, g.name_dialog.is_some());
        return;
    }
    if g.page != Page::Play {
        return;
    }
    ui.button(Action::Roster, ui.w * 0.5 - 239., 12., 478., 66.);
    ui.button(Action::Back, 180., 12., 146., 72.);
    ui.fill(188., 18., 130., 60., PANEL, 0.96);
    ui.center(l.pause(), 188., 32., 130., 25., WHITE);
    if g.list {
        return;
    }
    if !g.me().alive() || g.game.state.ended.is_some() {
        return;
    }
    let (origin, offset) = g.touch.stick().unwrap_or((Vec2::new(158., ui.h - 210.), Vec2::ZERO));
    let thumb = origin + offset.clamp_length_max(65.);
    ui.fill(origin.x - 78., origin.y - 78., 156., 156., NAVY, 0.41);
    ui.fill(origin.x - 2., origin.y - 70., 4., 140., WHITE, 0.44);
    ui.fill(origin.x - 70., origin.y - 2., 140., 4., WHITE, 0.44);
    ui.fill(thumb.x - 34., thumb.y - 34., 68., 68., NAVY, 0.88);
    ui.center(l.move_stick(), thumb.x - 34., thumb.y - 13., 68., 20., WHITE);

    for (i, item) in g.belt.into_iter().enumerate() {
        ui.button(Action::Select(item), ui.w / 2. - 279. + i as f32 * 62., ui.h - 98., 62., 82.);
    }
    let p = g.me();
    let empty = match g.input.item {
        Item::Ladder => p.pack.ladders == 0,
        Item::Stair => p.pack.stairs == 0,
        Item::Button => p.pack.buttons == 0,
        _ => false,
    };
    let label = match g.input.item {
        _ if empty => l.craft(),
        Item::Blade => l.attack(),
        Item::Axe => l.mine_hit(),
        Item::Bow => l.draw_bow(),
        Item::Tnt if p.tnt == 0 => l.empty(),
        Item::Tnt if g.game.state.nearby_cannon(g.local, &g.game.terrain).is_some() => l.fire(),
        Item::Tnt => l.place(),
        Item::Bucket => l.water(),
        Item::Brick | Item::Ladder | Item::Stair | Item::Button => l.build(),
    };
    let action = if empty { Action::OpenCraft } else { Action::Hold(key::ACTION) };
    let center = Vec2::new(ui.w - 200., ui.h - 202.);
    ui.pad = Some(ActionPad { center: center * ui.scale, scale: ui.scale, top: action });
    for (a, label, direction, rim) in [
        (action, label, Vec2::NEG_Y, GOLD),
        (Action::OpenCraft, l.craft(), Vec2::X, GOLD),
        (Action::Crouch, l.crouch(), Vec2::Y, TIDE),
        (Action::Hold(key::JUMP), l.jump(), Vec2::NEG_X, TIDE),
    ] {
        let on = match a {
            Action::Hold(bit) => g.touch.keys & bit != 0,
            Action::Crouch => g.touch.crouch,
            _ => false,
        };
        let mid = center + direction * (RADIUS * 0.5);
        ui.elements.push(Element {
            rect: ui.area(mid.x - HALF_WIDTH, mid.y - RADIUS * 0.5, HALF_WIDTH * 2., RADIUS),
            color: color(if on { rim } else { NAVY }).with_alpha(if on { 0.86 } else { 0.53 }),
            kind: Graphic::Sector(Rot2::from_sin_cos(direction.x, -direction.y)),
        });
        let Vec2 { x, y } = center + direction * 114.;
        ui.plate(x - 16., y + 21., 32., 4., if on { NAVY } else { rim });
        ui.center(label, x - 44., y - 17., 88., 24., if on { NAVY } else { WHITE });
    }
}

fn keyboard(ui: &mut Screen, l: &crate::locale::Texts, name: bool) {
    let (x, y) = (ui.w - 682., ui.h * 0.5 - 171.);
    ui.fill(x - 15., y - 16., 648., 369., NAVY, 0.97);
    let last = if name { "zxcvbnm" } else { "zxcvbnm.:/" };
    for (row, keys) in ["1234567890", "qwertyuiop", "asdfghjkl-", last].iter().enumerate() {
        for (i, ch) in keys.chars().enumerate() {
            let bx = x + 62. * i as f32;
            let by = y + 69. * row as f32;
            ui.button(Action::Type(ch), bx, by, 58., 63.);
            ui.plate(bx, by, 58., 63., PANEL);
            ui.center(ch.to_ascii_uppercase().to_string(), bx, by + 12., 58., 29., WHITE);
        }
    }
    if name {
        ui.button_label(Action::Type('_'), "_", x, y + 285., 116.);
    } else {
        ui.button_label(Action::Type('['), "[", x, y + 285., 58.);
        ui.button_label(Action::Type(']'), "]", x + 62., y + 285., 58.);
    }
    ui.button_label(Action::Type('<'), l.delete(), x + 124., y + 285., 236.);
    ui.button_label(if name { Action::ApplyName } else { Action::Back }, l.done(), x + 372., y + 285., 244.);
}
