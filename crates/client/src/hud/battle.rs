use super::*;
use crate::{practice::Drill, session::Kind, tiles::team_rgb};
use rift_arena::{
    BOW_CHARGE, CORE_CAPACITY, FLAG_LIMIT, Flag, HP, HZ, Item, Mode, RESET_TICKS, ROUND_TICKS, Team,
    world::{self, Block},
};

fn accent(t: Team) -> u32 {
    if t == Team::Tide { TIDE } else { FLARE }
}

pub(super) fn hud(ui: &mut Screen, g: &Session, eye: &Transform, lens: &Projection) {
    let cx = ui.w / 2.;
    let cy = ui.h / 2.;
    let s = &g.game.state;
    let p = g.me();
    if p.wet {
        ui.fill(0., 0., ui.w, ui.h, 0x24aced, 0.12);
    }
    ui.image(Icon::Fade, 0., ui.h - 163., ui.w, 163., Color::WHITE.with_alpha(0.58));
    if g.hurt > 0. {
        ui.fill(0., 0., ui.w, ui.h, 0xff3448, 0.18 * g.hurt);
        ui.fill(0., 0., ui.w, 7., 0xff4856, 0.8 * g.hurt);
        ui.fill(0., ui.h - 7., ui.w, 7., 0xff4856, 0.8 * g.hurt);
    }
    score(ui, g);
    if g.page == Page::Craft {
        belt(ui, g);
        return;
    }

    if let Some(end) = s.ended {
        ui.fill(0., 0., ui.w, ui.h, NAVY, 0.68);
        let title = match s.winner {
            None => "DRAW",
            Some(t) if t == p.team() => "VICTORY",
            _ => "DEFEAT",
        };
        ui.label(title, cx - 320., cy - 140., 640., 100., Face::Display, GOLD, Justify::Center);
        ui.center(
            format!("{} KOs     /     {} deaths     /     {} captures", p.kills, p.deaths, p.captures),
            cx - 350.,
            cy - 3.,
            700.,
            30.,
            WHITE,
        );
        ui.center(
            format!(
                "New round in {} s    /    {} for menu",
                (RESET_TICKS + end - s.tick).div_ceil(HZ),
                if g.touch.active { "Tap Pause" } else { "Esc" }
            ),
            cx - 350.,
            cy + 78.,
            700.,
            23.,
            SOFT,
        );
    } else if !p.alive() {
        ui.fill(0., 0., ui.w, ui.h, NAVY, 0.38);
        ui.center(
            format!("RESPAWN IN {:.1}", p.respawn as f32 / HZ as f32),
            cx - 260.,
            cy - 36.,
            520.,
            52.,
            WHITE,
        );
    } else {
        markers(ui, g, eye, lens);
        reticle(ui, g);
        belt(ui, g);
        if g.callout.1 > 0. {
            ui.fill(cx - 148., cy - 121., 296., 42., NAVY, 0.86);
            ui.center(&g.callout.0, cx - 148., cy - 115., 296., 24., GOLD);
        }
        let hint = if s.practice {
            ui.fill(cx - 284., 85., 568., 64., NAVY, 0.92);
            let name = g.drill.name(g.mode).to_uppercase();
            let header = if g.touch.active {
                if g.demo { format!("{name}    /    DEMO") } else { name }
            } else if g.demo {
                format!("{name}   /   DEMO      R to try     H to replay     T for next drill")
            } else if g.drill == Drill::Free {
                format!("{name}    /    R to reset    /    T for next drill")
            } else {
                format!("{name}    /    H to watch     R to reset     T for next drill")
            };
            ui.center(header, cx - 284., 90., 568., 17., GOLD);
            ui.center(
                if g.cleared && g.touch.active && g.demo {
                    "Demo complete. Tap Reset to try it yourself."
                } else if g.cleared && g.touch.active {
                    "Complete! Tap Next for another drill."
                } else if g.cleared && g.drill == Drill::Skyway && g.demo {
                    "Dive hit! Press R to try it yourself."
                } else if g.cleared && g.demo {
                    "Demo complete. Press R to try it yourself."
                } else if g.cleared {
                    "Complete! Press T for the next drill."
                } else {
                    g.drill.prompt(&g.game, g.touch.active)
                },
                cx - 284.,
                115.,
                568.,
                19.,
                if g.cleared { TIDE } else { WHITE },
            );
            ""
        } else if s.carrying(g.local) {
            if s.flags[p.team() as usize] == Flag::Home {
                "FLAG IN HAND    /    Return to your base"
            } else {
                "FLAG IN HAND    /    Recover your flag to score"
            }
        } else if s.holes[p.team() as usize] > 0 {
            "YOUR CORE IS LEAKING    /    Plug the gap with a brick"
        } else if s.mode == Mode::Flag && s.flags[p.team() as usize] != Flag::Home {
            "FLAG MISSING    /    Recover your flag"
        } else if g.startup < 7. {
            if s.mode == Mode::Core {
                "Break the enemy core seals with an axe or TNT"
            } else {
                "Steal their flag and bring it home"
            }
        } else {
            ""
        };
        if !hint.is_empty() {
            ui.fill(cx - 217., 85., 434., 31., NAVY, 0.91);
            ui.center(hint, cx - 217., 89., 434., 18., WHITE);
        }
    }

    for (i, (line, team, _)) in g.feed.iter().enumerate() {
        let y = 23. + i as f32 * 31.;
        ui.fill(ui.w - 205., y, 181., 27., NAVY, 0.91);
        ui.plate(ui.w - 205., y, 3., 27., accent(*team));
        ui.center(line, ui.w - 200., y + 2., 175., 17., WHITE);
    }
    if g.list {
        roster(ui, g);
    }
}

fn score(ui: &mut Screen, g: &Session) {
    let cx = ui.w / 2.;
    let s = &g.game.state;
    let time = if s.practice {
        "DRILL".into()
    } else {
        let t = ROUND_TICKS.saturating_sub(s.tick).div_ceil(HZ);
        format!("{:02}:{:02}", t / 60, t % 60)
    };
    ui.fill(cx - 239., 18., 478., 55., NAVY, 0.94);
    ui.center(time, cx - 50., 22., 100., 34., WHITE);
    for team in Team::ALL {
        let i = team as usize;
        let x = if i == 0 { cx - 239. } else { cx + 53. };
        let paint = accent(team);
        let value = s.scores[i];
        let (label, fraction) = if s.mode == Mode::Core {
            let frac = value as f32 / CORE_CAPACITY as f32;
            (format!("{}%", (frac * 100.).ceil() as i32), frac)
        } else {
            (format!("{value} / {FLAG_LIMIT}"), value as f32 / FLAG_LIMIT as f32)
        };
        ui.fill(x, 18., 186., 55., team_rgb(team), 0.14);
        ui.plate(x, 68., 186., 5., 0x30435a);
        ui.plate(if i == 0 { x + 186. * (1. - fraction) } else { x }, 68., 186. * fraction, 5., paint);
        let name = if i == 0 { "TIDE" } else { "FLARE" };
        ui.bold(name, x + 15., 29., 23., paint);
        ui.label(label, x + 83., 25., 88., 29., Face::Bold, WHITE, Justify::Right);
        if team == g.me().team() {
            ui.plate(x + 14., 21., if i == 0 { 37. } else { 48. }, 3., paint);
        }
    }
    ui.fill(24., 20., 205., 56., NAVY, 0.79);
    ui.icon(if s.mode == Mode::Core { Icon::Core } else { Icon::Flag }, 35., 30., 36.);
    ui.bold(s.mode.label(), 80., 24., 20., WHITE);
    ui.text(
        match g.kind {
            Kind::Bots if g.touch.active => "Offline".to_owned(),
            Kind::Practice if g.touch.active => "Practice".to_owned(),
            Kind::Bots => "Offline   /   F1 Help".to_owned(),
            Kind::Practice => "R Reset   /   F1 Help".to_owned(),
            Kind::Online => format!("Room  {}", g.room.chars().take(12).collect::<String>()),
        },
        80.,
        49.,
        14.,
        SOFT,
    );
}

fn markers(ui: &mut Screen, g: &Session, eye: &Transform, lens: &Projection) {
    let Projection::Perspective(lens) = lens else {
        return;
    };
    let s = &g.game.state;
    let (w, h) = (ui.w, ui.h);
    let project = |target: Vec3| {
        let local = eye.rotation.inverse() * (target - eye.translation);
        let factor = -0.5 * h / ((lens.fov * 0.5).tan() * local.z.min(-0.02));
        (local, vec2(w * 0.5 + local.x * factor, h * 0.5 - local.y * factor))
    };
    // Keep the fuse visible even during the two-charge training drill.
    for charge in s
        .shots
        .iter()
        .filter(|shot| matches!(shot.kind, rift_arena::ShotKind::Tnt | rift_arena::ShotKind::Charge))
    {
        let (at, screen) = project(charge.pos + Vec3::Y * 0.76);
        if at.z >= -0.4
            || at.length() > 14.
            || screen.x < 45.
            || screen.x > w - 45.
            || screen.y < 0.
            || screen.y > h - 125.
            || !g.game.terrain.visible(eye.translation, charge.pos + Vec3::Y * 0.1)
        {
            continue;
        }
        let wet = g.game.terrain.get(world::cell(charge.pos)) == Block::Water;
        let (label, paint) = if wet { ("WET", TIDE) } else { ("TNT", FLARE) };
        let tenths = (10 * charge.fuse as u32).div_ceil(HZ);
        let x = screen.x - 37.;
        let y = screen.y.max(175.) - 28.;
        ui.fill(x, y, 74., 24., NAVY, 0.93);
        ui.center(
            if charge.kind == rift_arena::ShotKind::Charge {
                format!("{label}  SET")
            } else {
                format!("{label}  {}.{}s", tenths / 10, tenths % 10)
            },
            x,
            y + 2.,
            74.,
            15.,
            paint,
        );
        ui.plate(x, y + 22., 74., 2., paint);
    }
    if s.practice && g.drill == Drill::Skyway {
        let guard = &s.players[1];
        let (at, mut screen) = project(g.view[guard.id] + Vec3::Y * 2.18);
        if screen.y < 184. {
            // Close to the guard, keep the label beside the shoulder, clear of the drill prompt.
            screen = project(g.view[guard.id] + Vec3::Y * 1.28).1;
            screen.x += 64. + 0.44 * h / (-at.z).max(0.5);
        }
        if guard.alive()
            && at.z < -0.5
            && at.length() < 15.
            && (45. ..w - 45.).contains(&screen.x)
            && (184. ..h - 150.).contains(&screen.y)
            && g.game.terrain.visible(eye.translation, guard.eye())
        {
            let (x, y) = (screen.x - 42., screen.y - 22.);
            ui.fill(x, y, 84., 25., NAVY, 0.93);
            ui.center(format!("GUARD   {}", guard.hp), x, y + 1., 84., 15., WHITE);
            ui.plate(x, y + 22., 84. * guard.hp as f32 / HP as f32, 3., FLARE);
        }
    }
    if s.practice && g.drill != Drill::Free {
        return;
    }
    let own = g.me().team();
    // Call out the nearest stockpile while there is still a choice to rush or gear up.
    if g.me().pos.x.abs() > 33.
        && !g.me().pack.plate
        && let Some(at) = s
            .arena
            .iron_nodes(own)
            .into_iter()
            .filter(|&at| g.game.terrain.get(at) == Block::Iron)
            .min_by_key(|&at| (-at.y, (world::center(at).distance_squared(g.me().eye()) * 100.) as i32))
    {
        let target = world::center(at) + Vec3::Y * 0.6;
        let (local, screen) = project(target);
        if local.z < -0.5
            && local.length() < 7.
            && screen.x > 90.
            && screen.x < ui.w - 90.
            && screen.y > 206.
            && screen.y < ui.h - 145.
        {
            let bx = screen.x - 75.;
            let by = screen.y - 39.;
            ui.fill(bx, by, 150., 33., NAVY, 0.9);
            ui.icon(Icon::Iron, bx + 5., by + 1., 30.);
            ui.bold("2   /   MINE IRON", bx + 41., by + 7., 16., WHITE);
            ui.plate(bx + 62., by + 31., 26., 3., GOLD);
        }
    }
    let mut mark = |team: Team, label: &str, target: Vec3, lift: f32, offset: f32| {
        let (at, screen) = project(target + Vec3::Y * lift);
        let distance = g.me().pos.distance(target).round() as i32;
        let marker_color = accent(team);
        if at.z < -0.5 && screen.x > 58. && screen.x < ui.w - 58. && screen.y > 173. && screen.y < ui.h - 130.
        {
            ui.image(Icon::Marker, screen.x - 13., screen.y - 28., 26., 26., color(marker_color));
            ui.fill(screen.x - 49., screen.y - 54., 98., 24., NAVY, 0.91);
            ui.center(format!("{label}  {distance}m"), screen.x - 49., screen.y - 52., 98., 15., WHITE);
        } else if distance > 6 {
            let x = if at.x < 0. { 39. } else { ui.w - 39. };
            let y = ui.h / 2. + offset;
            ui.image(Icon::Marker, x - 15., y - 15., 30., 30., color(marker_color));
            ui.fill(x - 31., y + 17., 62., 21., NAVY, 0.91);
            ui.center(label, x - 31., y + 19., 62., 14., WHITE);
        }
    };
    let enemy = own.other();
    if s.mode == Mode::Core {
        mark(enemy, "CORE", s.arena.home(enemy), 5.25, 0.);
        if s.holes[own as usize] > 0 {
            mark(own, "REPAIR", s.arena.home(own), 5.25, -76.);
        }
    } else {
        if !s.carrying(g.local) {
            let task = if matches!(s.flags[enemy as usize], Flag::Held(_)) { "ESCORT" } else { "FLAG" };
            mark(enemy, task, s.flag_pos(enemy), 4.4, 0.);
        }
        if s.flags[own as usize] != Flag::Home {
            mark(own, "RECOVER", s.flag_pos(own), 4.4, -76.);
        } else if s.carrying(g.local) {
            mark(own, "BASE", s.arena.home(own), 4.4, 0.);
        }
    }
    for p in &s.players {
        if p.id == g.local || !p.alive() {
            continue;
        }
        let head = g.view[p.id] + Vec3::Y * 2.15;
        let (at, screen) = project(head);
        if at.z >= -0.8
            || at.length() > 22.
            || screen.x < 37.
            || screen.x > ui.w - 37.
            || screen.y < 90.
            || screen.y > ui.h - 120.
        {
            continue;
        }
        if !g.game.terrain.visible(eye.translation, p.eye()) {
            continue;
        }
        let x = screen.x - 33.;
        let y = screen.y;
        ui.fill(x, y, 66., 21., NAVY, 0.91);
        ui.center(p.name(), x, y, 66., 15., WHITE);
        if p.pack.plate {
            ui.fill(x - 25., y, 23., 24., NAVY, 0.91);
            ui.icon(Icon::Plate, x - 24., y + 1., 21.);
        }
        ui.plate(x, y + 21., 66. * p.hp as f32 / HP as f32, 3., accent(p.team()));
    }
}

fn reticle(ui: &mut Screen, g: &Session) {
    let (x, y) = (ui.w / 2., ui.h / 2.);
    let p = g.me();
    for (c, thickness) in [(NAVY, 4.), (if g.confirm > 0. { 0xff684e } else { WHITE }, 2.)] {
        let start = if thickness > 2. { 3. } else { 4. };
        let length = if thickness > 2. { 9. } else { 7. };
        for f in [-1., 1.] {
            let d = if f > 0. { start } else { -start - length };
            ui.plate(x + d, y - thickness / 2., length, thickness, c);
            ui.plate(x - thickness / 2., y + d, thickness, length, c);
        }
    }
    ui.plate(x - 1., y - 1., 2., 2., WHITE);
    let progress = if let Some(v) = p.mining {
        let b = g.game.terrain.get(v);
        Some(p.progress as f32 / (2. * b.mining_ticks() as f32))
    } else if p.draw > 0 {
        Some(p.draw as f32 / BOW_CHARGE as f32)
    } else if p.cooldown > 0 {
        Some(1. - (p.cooldown as f32 / if p.item == Item::Axe { 24. } else { 14. }).min(1.))
    } else {
        None
    };
    if let Some(f) = progress {
        ui.plate(x - 25., y + 21., 50., 6., NAVY);
        ui.plate(x - 24., y + 22., 48. * f, 4., GOLD);
    }
}

fn belt(ui: &mut Screen, g: &Session) {
    let (x, y) = (ui.w / 2. - 277., ui.h - 88.);
    let p = g.me();
    let current = g.input.item;
    let cannon = g.game.state.nearby_cannon(g.local, &g.game.terrain).map(|i| &g.game.state.cannons[i]);
    let guide = match current {
        Item::Blade | Item::Axe if g.touch.active && p.dive > 0 => {
            "WATER SAVE    /    Attack for a critical hit!"
        }
        Item::Blade if g.touch.active => "Blade    /    Hold guard to block",
        Item::Axe if g.touch.active => "Axe    /    Hold to mine or break a guard",
        Item::Bow if g.touch.active => "Bow    /    Hold to draw, release to fire",
        Item::Bucket if g.touch.active => "Water    /    Aim down and pour before landing",
        Item::Tnt if cannon.is_some_and(|c| c.reload > 0) => "Cannon    /    Reloading...",
        Item::Tnt if cannon.is_some() && g.touch.active => "Cannon    /    Aim and tap Fire",
        Item::Tnt if cannon.is_some() => "Cannon    /    Aim and left click to fire TNT",
        _ if cannon.is_some() && !g.touch.active => "Fixed cannon nearby    /    Select 6 to aim",
        _ if cannon.is_some() => "Fixed cannon nearby    /    Select TNT to aim",
        Item::Tnt if g.touch.active => "TNT    /    Place charges, then tap Ignite",
        Item::Brick if g.touch.active => "Brick    /    Move forward and hold Build",
        Item::Ladder if g.touch.active => "Ladder    /    Build against a wall to climb",
        Item::Stair if g.touch.active => "Stair    /    Crouch and build while moving forward",
        Item::Button if g.touch.active => "Button    /    Build on bedrock to deny placement",
        Item::Blade | Item::Axe if p.dive > 0 => "WATER SAVE    /    Left click for a critical hit!",
        _ if p.dive > 0 => "WATER SAVE    /    Switch to 1 or 2 and strike!",
        Item::Blade if p.pack.blade => "Iron blade    /    34 damage     Right shield",
        Item::Axe if p.pack.axe => "Iron axe    /    44 damage     Mine 50% faster",
        Item::Blade => "Blade    /    Left strike     Right shield",
        Item::Axe => "Axe    /    Hold left to mine or break a guard",
        Item::Bow => "Bow    /    Hold left to draw, release to fire",
        Item::Brick => "Brick    /    W + hold right to bridge forward",
        Item::Bucket if p.refill > 0 => "Water    /    Right click the water source to refill",
        Item::Bucket => "Water    /    Right on the ground before landing",
        Item::Tnt => "TNT    /    Right to place     Left to ignite",
        Item::Ladder if p.pack.ladders == 0 => "Ladder    /    E then 4 to craft eight for 4 bricks",
        Item::Stair if p.pack.stairs == 0 => "Stair    /    E then 5 to craft eight for 8 bricks",
        Item::Button if p.pack.buttons == 0 => "Button    /    E then 6 to craft eight for 2 bricks",
        Item::Ladder => "Ladder    /    Hold right on a wall     W to climb",
        Item::Stair => "Stair    /    Aim down     Shift + W + right to climb",
        Item::Button => "Button    /    Right on bedrock to block building",
    };
    ui.fill(x - 5., y - 5., 564., 69., NAVY, 0.91);
    for (i, item) in Item::ALL.into_iter().enumerate() {
        let sx = x + 62. * i as f32;
        let selected = item == current;
        let col = if selected { GOLD } else { 0x576880 };
        ui.fill(sx, y, 58., 58., col, if selected { 1. } else { 0.72 });
        ui.plate(sx + 2., y + 2., 54., 54., if selected { 0x3b4050 } else { PANEL });
        let icon = match item {
            Item::Blade if p.pack.blade => Icon::IronBlade,
            Item::Axe if p.pack.axe => Icon::IronAxe,
            _ => ICONS[i],
        };
        let empty = matches!(item, Item::Ladder if p.pack.ladders == 0)
            || matches!(item, Item::Stair if p.pack.stairs == 0)
            || matches!(item, Item::Button if p.pack.buttons == 0);
        ui.image(icon, sx + 9., y + 9., 41., 41., Color::WHITE.with_alpha(if empty { 0.41 } else { 1. }));
        ui.bold(format!("{}", (i + 1) % 10), sx + 5., y + 1., 15., if selected { GOLD } else { SOFT });
        let count = match item {
            Item::Brick => Some(p.bricks.to_string()),
            Item::Ladder => Some(p.pack.ladders.to_string()),
            Item::Stair => Some(p.pack.stairs.to_string()),
            Item::Button => Some(p.pack.buttons.to_string()),
            Item::Tnt => Some(p.tnt.to_string()),
            Item::Bucket if p.refill > 0 => Some(format!("{}s", (p.refill as u32).div_ceil(HZ))),
            _ => None,
        };
        if let Some(count) = count {
            ui.fill(sx + 32., y + 37., 23., 18., NAVY, 0.94);
            ui.center(count, sx + 32., y + 37., 23., 15., if empty { SOFT } else { WHITE });
        }
    }
    if g.page != Page::Craft {
        ui.fill(x + 45., y - 81., 464., 31., NAVY, 0.91);
        ui.center(guide, x + 45., y - 77., 464., 18., if p.dive > 0 { GOLD } else { WHITE });
        if p.dive > 0 {
            ui.plate(x + 45., y - 52., 464. * p.dive as f32 / rift_arena::DIVE_TICKS as f32, 3., GOLD);
        }
    }

    let right = ui.w - 252.;
    ui.fill(right, y - 8., 224., 75., NAVY, 0.91);
    if g.touch.active {
        ui.bold("CRAFT", right + 16., y - 1., 26., GOLD);
    } else {
        ui.key("E", right + 12., y + 1., 27.);
        ui.bold("CRAFT", right + 48., y + 1., 21., GOLD);
    }
    ui.icon(Icon::Iron, right + 114., y - 3., 33.);
    ui.bold(format!("{} IRON", p.pack.iron), right + 151., y + 2., 19., WHITE);
    ui.plate(right + 12., y + 33., 200., 1., 0x445571);
    let status = if p.pack.plate { "Iron armor    /    -30% hits" } else { "No armor" };
    ui.image(
        Icon::Plate,
        right + 13.,
        y + 36.,
        25.,
        25.,
        Color::WHITE.with_alpha(if p.pack.plate { 1. } else { 0.55 }),
    );
    ui.text(status, right + 47., y + 38., 16., if p.pack.plate { WHITE } else { SOFT });
    let height = (p.pos.y - world::DECK as f32 - 1.).round() as i32;
    if height > 2 {
        ui.fill(right + 64., y - 40., 160., 26., NAVY, 0.91);
        ui.center(
            format!("ABOVE DECK    +{height} m"),
            right + 64.,
            y - 37.,
            160.,
            16.,
            if height >= 6 { GOLD } else { WHITE },
        );
    }

    let halves = (p.hp.max(0) * 20 + HP - 1) / HP;
    ui.fill(x - 5., y - 43., 303., 33., NAVY, 0.93);
    for i in 0..10 {
        let icon = match halves - i * 2 {
            n if n >= 2 => Icon::Heart,
            1 => Icon::HalfHeart,
            _ => Icon::EmptyHeart,
        };
        let bounce = if g.hurt > 0. && i % 2 == 0 { g.hurt * 4. } else { 0. };
        ui.icon(icon, x + 29.4 * i as f32, y - 42. - bounce, 31.);
    }
    let left = 28.;
    ui.fill(left, y - 8., 224., 75., NAVY, 0.91);
    ui.icon(Icon::Shield, left + 11., y + 1., 31.);
    ui.bold("SHIELD", left + 49., y + 3., 21., WHITE);
    ui.bold(p.team().name().to_uppercase(), left + 149., y + 3., 21., accent(p.team()));
    ui.plate(left + 14., y + 51., 196., 4., 0x384459);
    ui.plate(
        left + 14.,
        y + 51.,
        196. * (1. - p.shield_lock as f32 / 75.),
        4.,
        if p.guarding { GOLD } else { TIDE },
    );

    if p.shield_lock > 0 || p.guarding {
        let (text, paint) = if p.guarding {
            ("GUARDING".to_owned(), GOLD)
        } else {
            (format!("SHIELD  {:.1} s", p.shield_lock as f32 / HZ as f32), FLARE)
        };
        ui.fill(left, y - 40., 145., 26., NAVY, 0.91);
        ui.icon(Icon::Shield, left + 6., y - 38., 22.);
        ui.center(text, left + 29., y - 37., 110., 16., paint);
    } else if p.immunity > 0 && !g.game.state.practice {
        ui.fill(left, y - 40., 170., 26., NAVY, 0.91);
        ui.center("SPAWN PROTECTION", left, y - 37., 170., 16., TIDE);
    }
    if g.page == Page::Craft {
        return;
    }
    let w = &g.game.terrain;
    if let Some(h) = rift_arena::targeting(p, w) {
        let b = w.get(h.voxel);
        let guarded = b == Block::Button
            || w.get(h.outside()) == Block::Button
            || w.get(h.outside() - IVec3::Y) == Block::Button;
        let hint = match current {
            Item::Axe if b == Block::Button && g.touch.active => "BUTTON    /    Hold Mine to remove",
            Item::Axe if b == Block::Button => "BUTTON    /    Hold left to remove",
            Item::Axe if b == Block::Iron => "IRON BLOCK    /    +3 iron",
            Item::Axe if b == Block::Bedrock => "BEDROCK    /    Place a button here",
            Item::Axe if !b.breakable() || b.seal() && b.team() == Some(p.team()) => "PROTECTED",
            Item::Axe if g.arena.defense_floor(h.voxel) => "Mine to expose bedrock",
            Item::Brick | Item::Stair | Item::Ladder if guarded => "BUTTON    /    Clear it with your axe",
            Item::Button if b == Block::Button => "BUTTON ACTIVE    /    Build spot denied",
            Item::Button if b != Block::Bedrock => "Dig down to bedrock by the objective",
            _ => "",
        };
        if !hint.is_empty() {
            let active = current == Item::Button && b == Block::Button;
            let y = ui.h * 0.5 + if active { -68. } else { 37. };
            ui.fill(ui.w * 0.5 - 155., y, 310., 28., NAVY, 0.88);
            ui.center(hint, ui.w * 0.5 - 155., y + 3., 310., 17., if active { TIDE } else { GOLD });
        }
    }
}

fn roster(ui: &mut Screen, g: &Session) {
    let x = ui.w * 0.5 - 406.;
    let rows = g.game.state.players.len().div_ceil(2).clamp(4, Session::ROSTER_ROWS);
    let step = if rows <= 8 { 48. } else { 32. };
    let height = 154. + rows as f32 * step;
    let y = (ui.h - height) * 0.5;
    ui.fill(x, y, 812., height, NAVY, 0.97);
    if g.roster_pages() > 1 {
        ui.center(
            format!("PAGE {} / {}", g.roster_page + 1, g.roster_pages()),
            x + 320.,
            y + 18.,
            172.,
            21.,
            GOLD,
        );
        if g.touch.active {
            ui.button_label(Action::RosterPage, "NEXT PAGE", x + 600., y + 11., 180.);
        } else {
            ui.bold("SCROLL  /  PG UP  /  PG DN", x + 586., y + 21., 17., SOFT);
        }
    }
    ui.title("TEAMS", x + 27., y + 9., 38., WHITE);
    for team in Team::ALL {
        let bx = x + 26. + team as usize as f32 * 388.;
        ui.plate(bx, y + 74., 365., 3., accent(team));
        ui.bold(team.name().to_uppercase(), bx, y + 84., 21., accent(team));
        ui.bold("KOs      DEATHS     CAPS", bx + 181., y + 87., 16., SOFT);
        for (i, p) in g
            .game
            .state
            .players
            .iter()
            .filter(|p| p.team() == team)
            .skip(g.roster_page * Session::ROSTER_ROWS)
            .take(Session::ROSTER_ROWS)
            .enumerate()
        {
            let by = y + 123. + i as f32 * step;
            ui.plate(bx, by, 365., step - 3., PANEL);
            let by = by + (step - 48.) * 0.5;
            let guard = g.kind == Kind::Practice && p.id != g.local;
            ui.bold(if guard { "Guard" } else { p.name() }, bx + 12., by + 8., 21., WHITE);
            ui.bold(
                if p.id == g.local {
                    "YOU"
                } else if guard {
                    "DRILL"
                } else if p.bot {
                    "BOT"
                } else {
                    "LIVE"
                },
                bx + 107.,
                by + 10.,
                16.,
                accent(team),
            );
            for (i, stat) in [p.kills, p.deaths, p.captures].into_iter().enumerate() {
                ui.center(stat.to_string(), bx + 171. + i as f32 * 65., by + 8., 51., 21., WHITE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Options;
    use rift_arena::{Shot, ShotKind};

    #[test]
    fn rig_timers_distinguish_the_short_wet_fuse_from_the_dry_payload() {
        let mut g = Session::new(&Options::default());
        g.drill = Drill::Rig;
        g.game = g.drill.begin(g.mode, g.arena);
        g.game.terrain.set(ivec3(2, 9, 0), Block::Water);
        for (id, x, fuse) in [(0, 2.5, 35), (1, 4.5, 66)] {
            g.game.state.shots.push(Shot {
                id,
                owner: 0,
                kind: ShotKind::Tnt,
                pos: vec3(x, 9.025 + id as f32, 0.5),
                vel: Vec3::ZERO,
                fuse,
            });
        }
        let eye = Transform::from_translation(g.me().eye()).looking_to(vec3(1., -0.19, 0.), Vec3::Y);
        let mut ui = Screen::new(&Window::default(), None);
        markers(&mut ui, &g, &eye, &Projection::Perspective(PerspectiveProjection::default()));
        let labels: Vec<_> = ui
            .elements
            .iter()
            .filter_map(|e| match &e.kind {
                Graphic::Text(s, ..) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(labels, ["WET  1.2s", "TNT  2.2s"]);
    }
}
