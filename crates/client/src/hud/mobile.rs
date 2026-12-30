use super::*;
use rift_arena::{Item, key};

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
    // The full square around each inset disc accepts touches. Adjacent squares
    // meet at their corners so a finger can start outside the visible rim.
    let step = 114.;
    let center = Vec2::new(ui.w - 200., ui.h - 202.);
    for (a, label, direction, rim) in [
        (action, label, Vec2::NEG_Y, GOLD),
        (Action::OpenCraft, l.craft(), Vec2::X, GOLD),
        (Action::Hold(key::JUMP), l.jump(), Vec2::Y, TIDE),
        (Action::Crouch, l.crouch(), Vec2::NEG_X, TIDE),
    ] {
        let on = match a {
            Action::Hold(bit) => g.touch.keys & bit != 0,
            Action::Crouch => g.touch.crouch,
            _ => false,
        };
        let Vec2 { x, y } = center + direction * step;
        ui.button(a, x - step / 2., y - step / 2., step, step);
        ui.elements.push(Element {
            rect: ui.area(x - 50., y - 50., 100., 100.),
            color: color(if on { rim } else { NAVY }).with_alpha(if on { 1. } else { 0.82 }),
            kind: Graphic::Disc,
        });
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
