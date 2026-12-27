use super::*;
use rift_arena::{Recipe, crafting::BATCH};

pub(super) fn panel(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    let p = g.me();
    let (x, y) = (ui.w * 0.5 - 458., ui.h * 0.5 - 253.);
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.58);
    ui.fill(x - 6., y, 928., 526., 0x031124, 0.53);
    ui.plate(x, y, 916., 516., NAVY);
    ui.plate(x, y, 916., 4., GOLD);
    ui.title(l.craft(), x + 27., y + 11., 144., 52., WHITE);
    ui.text(
        if g.touch.active { l.tap_recipe() } else { l.click_recipe() },
        x + 181.,
        y + 23.,
        550.,
        18.,
        WHITE,
    );
    ui.text(
        if g.touch.active { l.craft_touch() } else { l.craft_shift() },
        x + 181.,
        y + 47.,
        550.,
        16.,
        SOFT,
    );
    ui.button_label(
        Action::Back,
        if g.touch.active { l.close() } else { l.close_key() },
        x + 745.,
        y + 20.,
        144.,
    );

    for (col, title, icon, count, name) in [
        (0., l.gear(), Icon::Iron, p.pack.iron, l.iron()),
        (1., l.building(), Icon::Brick, p.bricks, l.bricks()),
    ] {
        let bx = x + 27. + 441. * col;
        ui.plate(bx, y + 94., 421., 1., 0x34485f);
        ui.bold(title, bx, y + 108., 275., 21., if col == 0. { 0xc3deef } else { TIDE });
        ui.icon(icon, bx + 305., y + 104., 31.);
        ui.bold(format!("{count} {name}"), bx + 343., y + 108., 78., 21., WHITE);
    }

    for (i, r) in Recipe::ALL.into_iter().enumerate() {
        let (icon, info) = match r {
            Recipe::Plate => (Icon::Plate, l.armor_info()),
            Recipe::Blade => (Icon::IronBlade, l.sword_info()),
            Recipe::Axe => (Icon::IronAxe, l.axe_info()),
            Recipe::Ladders if g.touch.active => (Icon::Ladder, l.ladder_touch_info()),
            Recipe::Ladders => (Icon::Ladder, l.ladder_info()),
            Recipe::Stairs => (Icon::Stair, l.stairs_info()),
            Recipe::Buttons => (Icon::Button, l.button_info()),
        };
        let bx = x + 27. + (i / 3) as f32 * 441.;
        let by = y + 147. + (i % 3) as f32 * 98.;
        let gear = r.iron() != 0;
        let enough = r.available(p);
        let full = r.full(&p.pack);
        let hover = ui.button(Action::Craft(r), bx, by, 421., 88.);
        let selected = hover && enough;
        ui.plate(bx, by, 421., 88., if selected { GOLD } else { 0x2d455f });
        ui.plate(
            bx + 2.,
            by + 2.,
            417.,
            84.,
            if selected {
                0x334663
            } else if enough {
                PANEL
            } else {
                0x132339
            },
        );
        if full && gear {
            ui.plate(bx, by, 4., 88., TIDE);
        }
        let hotkey = (i + 1).to_string();
        ui.key(&hotkey, bx + 11., by + 30., 25.);
        ui.icon(icon, bx + 42., by + 17., 54.);
        let label = if gear { l.recipe(r).to_owned() } else { format!("{BATCH} {}", l.recipe(r)) };
        ui.bold(label, bx + 106., by + 13., 208., 24., if selected { GOLD } else { WHITE });
        ui.text(info, bx + 106., by + 49., 305., 15., 0xc2d1e0);
        let cost = if full {
            if gear { l.equipped().into() } else { l.pack_full().into() }
        } else if gear {
            l.messages.iron_cost(r.iron()).to_string()
        } else {
            l.messages.brick_cost(r.bricks()).to_string()
        };
        let price = if full {
            TIDE
        } else if enough {
            GOLD
        } else {
            FLARE
        };
        ui.fill(bx + 320., by + 13., 87., 27., price, 0.1);
        ui.center(cost, bx + 320., by + 16., 87., 17., price);
    }

    ui.icon(Icon::Axe, x + 27., y + 461., 34.);
    let (msg, paint) =
        if g.notice.is_empty() { (l.craft_tip(), 0xbccee1) } else { (g.notice.as_str(), FLARE) };
    ui.text(msg, x + 74., y + 467., 821., 17., paint);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Options;

    #[test]
    fn cards_use_the_same_order_for_mouse_and_keyboard() {
        let g = Session::new(&Options::default());
        let mut ui = Screen::new(&Window::default(), None);
        panel(&mut ui, &g);
        let areas = Hotspots(ui.spots);
        for (i, r) in Recipe::ALL.into_iter().enumerate() {
            let at = vec2(ui.w / 2. - 220. + 441. * (i / 3) as f32, ui.h / 2. - 64. + 98. * (i % 3) as f32);
            assert!(areas.at(at * ui.scale) == Some(Action::Craft(r)));
        }
    }
}
