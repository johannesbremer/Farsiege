use super::*;
use rift_arena::{Recipe, crafting::BATCH};

pub(super) fn panel(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    let p = g.me();
    let (x, y) = (ui.w * 0.5 - 458., ui.h * 0.5 - 222.);
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.58);
    ui.fill(x - 6., y, 928., 454., 0x031124, 0.53);
    ui.plate(x, y, 916., 444., NAVY);
    ui.plate(x, y, 916., 4., GOLD);
    ui.title(l.craft(), x + 27., y + 11., 144., 52., WHITE);
    if !g.notice.is_empty() {
        ui.center(&g.notice, x + 181., y + 29., 550., 20., FLARE);
    }
    ui.shortcut(Action::Back, l.close(), "E", x + 745., y + 20., 144.);

    for (col, icon, balance) in [
        (0., Icon::Iron, l.messages.iron_cost(p.pack.iron)),
        (1., Icon::Brick, l.messages.brick_cost(p.bricks)),
    ] {
        let bx = x + 27. + 441. * col;
        ui.plate(bx, y + 83., 421., 1., 0x34485f);
        ui.icon(icon, bx, y + 93., 31.);
        ui.bold(balance.to_string(), bx + 39., y + 96., 370., 21., WHITE);
    }

    for (i, r) in Recipe::ALL.into_iter().enumerate() {
        let icon = match r {
            Recipe::Plate => Icon::Plate,
            Recipe::Blade => Icon::IronBlade,
            Recipe::Axe => Icon::IronAxe,
            Recipe::Ladders => Icon::Ladder,
            Recipe::Stairs => Icon::Stair,
            Recipe::Buttons => Icon::Button,
        };
        let bx = x + 27. + (i / 3) as f32 * 441.;
        let by = y + 133. + (i % 3) as f32 * 98.;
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
        let inset = if ui.touch { 14. } else { 42. };
        ui.icon(icon, bx + inset, by + 17., 54.);
        let label = if gear { l.recipe(r).to_owned() } else { format!("{BATCH} {}", l.recipe(r)) };
        ui.bold(label, bx + inset + 64., by + 29., 250. - inset, 24., if selected { GOLD } else { WHITE });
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
        ui.fill(bx + 320., by + 30., 87., 27., price, 0.1);
        ui.center(cost, bx + 320., by + 33., 87., 17., price);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Options;

    #[test]
    fn cards_use_the_same_order_for_mouse_and_keyboard() {
        let g = Session::new(&Options::default());
        let mut ui = Screen::new(&Window::default(), &g);
        panel(&mut ui, &g);
        let areas = Hotspots { buttons: ui.spots, pad: ui.pad };
        for (i, r) in Recipe::ALL.into_iter().enumerate() {
            let at = vec2(ui.w / 2. - 220. + 441. * (i / 3) as f32, ui.h / 2. - 64. + 98. * (i % 3) as f32);
            assert!(areas.at(at * ui.scale) == Some(Action::Craft(r)));
        }
    }
}
