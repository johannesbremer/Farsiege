use super::*;
use crate::{practice::Drill, session::Kind};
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
    ui.button_label(Action::Back, l.pause(), 244., 26., 106.);
    if g.kind == Kind::Practice {
        ui.button_label(Action::Restart, l.reset(), 24., 93., 96.);
        ui.button_label(Action::Drill(g.drill.next()), l.next(), 130., 93., 96.);
        if g.drill != Drill::Free {
            ui.button_label(Action::Watch, l.demo(), 236., 93., 96.);
        }
    }
    if g.list {
        return;
    }
    if !g.me().alive() || g.game.state.ended.is_some() || g.demo {
        return;
    }
    let (origin, offset) = g.touch.stick().unwrap_or((Vec2::new(149., ui.h - 261.), Vec2::ZERO));
    let thumb = origin + offset.clamp_length_max(65.);
    ui.fill(origin.x - 78., origin.y - 78., 156., 156., NAVY, 0.41);
    ui.fill(origin.x - 2., origin.y - 70., 4., 140., WHITE, 0.44);
    ui.fill(origin.x - 70., origin.y - 2., 140., 4., WHITE, 0.44);
    ui.fill(thumb.x - 34., thumb.y - 34., 68., 68., NAVY, 0.88);
    ui.center(
        if g.touch.keys & key::SPRINT != 0 { l.run() } else { l.move_stick() },
        thumb.x - 34.,
        thumb.y - 13.,
        68.,
        20.,
        WHITE,
    );

    for (i, item) in g.belt.into_iter().enumerate() {
        ui.button(Action::Select(item), ui.w / 2. - 279. + i as f32 * 62., ui.h - 98., 62., 82.);
    }
    ui.button(Action::OpenCraft, ui.w - 255., ui.h - 98., 231., 82.);
    let (x, y) = (ui.w - 276., ui.h - 333.);
    let attack = match g.input.item {
        Item::Axe => l.mine_hit(),
        Item::Bow => l.draw_bow(),
        Item::Tnt if g.me().tnt == 0 => l.empty(),
        Item::Tnt if g.game.state.nearby_cannon(g.local, &g.game.terrain).is_some() => l.fire(),
        _ => l.attack(),
    };
    let empty = matches!(g.input.item,Item::Ladder if g.me().pack.ladders==0)
        || matches!(g.input.item,Item::Stair if g.me().pack.stairs==0)
        || matches!(g.input.item,Item::Button if g.me().pack.buttons==0);
    let use_tool = match g.input.item {
        _ if empty => l.craft(),
        Item::Tnt if g.me().tnt == 0 => l.empty(),
        Item::Blade | Item::Axe => l.guard(),
        Item::Bucket => l.water(),
        Item::Tnt => l.place(),
        Item::Brick | Item::Ladder | Item::Stair | Item::Button => l.build(),
        _ => l.use_tool(),
    };
    for (a, label, dx, dy) in [
        (Action::Hold(key::ATTACK), attack, 0., 0.),
        (if empty { Action::OpenCraft } else { Action::Hold(key::USE) }, use_tool, 127., 0.),
        (Action::Crouch, l.crouch(), 0., 92.),
        (Action::Hold(key::JUMP), l.jump(), 127., 92.),
    ] {
        let on = match a {
            Action::Hold(bit) => g.touch.keys & bit != 0,
            _ => g.touch.crouch,
        };
        let (bx, by) = (x + dx, y + dy);
        ui.button(a, bx, by, 116., 81.);
        ui.fill(bx, by, 116., 81., if on { GOLD } else { NAVY }, 0.83);
        ui.plate(bx, by + 78., 116., 3., if dy == 0. { GOLD } else { TIDE });
        ui.center(label, bx, by + 24., 116., 23., if on { NAVY } else { WHITE });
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
