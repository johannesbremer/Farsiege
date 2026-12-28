use super::*;
use crate::{practice::Drill, session::Kind, tiles::team_rgb};
use rift_arena::{
    BOW_CHARGE, CORE_CAPACITY, FLAG_LIMIT, Flag, HP, HZ, Item, Mode, RESET_TICKS, ROUND_TICKS, Team,
    world::{self, Block},
};

fn death_line(l: &crate::locale::Texts, death: rift_arena::Death, players: &[rift_arena::Player]) -> String {
    use rift_arena::DamageSource::*;
    let label = |source| match source {
        Blade => l.hit_blade(),
        Axe => l.hit_axe(),
        Arrow => l.hit_arrow(),
        Cannon => l.cannon(),
        Tnt => l.tnt(),
        Fall => l.hit_fall(),
        Void => l.hit_void(),
    };
    let cause = label(death.cause);
    let Some(killer) = death.killer.and_then(|id| players.get(id)) else { return cause.into() };
    let name = killer.name();
    match death.weapon {
        Some(weapon) if weapon != death.cause => format!("{name}  /  {}  /  {cause}", label(weapon)),
        _ => format!("{name}  /  {cause}"),
    }
}

fn accent(t: Team) -> u32 {
    if t == Team::Tide { TIDE } else { FLARE }
}

pub(super) fn hud(ui: &mut Screen, g: &Session, eye: &Transform, lens: &Projection) {
    let l = &g.lang;
    let cx = ui.w / 2.;
    let cy = ui.h / 2.;
    let s = &g.game.state;
    let p = g.me();
    if p.wet {
        ui.fill(0., 0., ui.w, ui.h, 0x24aced, 0.12);
    }
    ui.image(Icon::Fade, 0., ui.h - 163., ui.w, 163., Color::WHITE.with_alpha(0.58));
    if g.hurt > 0. {
        // The tint clears in 125 ms. Keep the bearing readable for longer.
        let flash = ((g.hurt - 0.65) / 0.35).max(0.);
        ui.fill(0., 0., ui.w, ui.h, 0xff947d, 0.075 * flash);
        if let Some(bearing) = g.attacker_bearing {
            let angle = bearing - g.input.yaw;
            for step in -3..=3 {
                let a = angle + step as f32 * 0.08;
                ui.fill(cx + 56. * a.sin() - 3., cy - 56. * a.cos() - 3., 6., 6., 0xff4856, g.hurt);
            }
        }
        ui.fill(0., 0., ui.w, 4., 0xff4856, 0.45 * g.hurt);
        ui.fill(0., ui.h - 4., ui.w, 4., 0xff4856, 0.45 * g.hurt);
    }
    score(ui, g);
    if g.page == Page::Craft {
        belt(ui, g);
        return;
    }

    if let Some(end) = s.ended {
        ui.fill(0., 0., ui.w, ui.h, NAVY, 0.68);
        let title = match s.winner {
            None => l.tie(),
            Some(t) if t == p.team() => l.victory(),
            _ => l.defeat(),
        };
        ui.label(title, cx - 320., cy - 140., 640., 100., Face::Display, GOLD, Justify::Center);
        ui.center(
            if s.mode == Mode::Core {
                l.messages.core_stats(p.kills, p.deaths, p.drain, p.repairs).to_string()
            } else {
                l.messages.stats(p.kills, p.deaths, p.captures).to_string()
            },
            cx - 350.,
            cy - 3.,
            700.,
            30.,
            WHITE,
        );
        ui.center(
            l.messages
                .new_round(
                    (RESET_TICKS + end - s.tick).div_ceil(HZ),
                    if g.touch.active { l.tap_pause() } else { "Esc" },
                )
                .to_string(),
            cx - 350.,
            cy + 78.,
            700.,
            23.,
            SOFT,
        );
    } else if !p.alive() {
        ui.fill(0., 0., ui.w, ui.h, 0x980b20, 0.42);
        if let Some(death) = p.death {
            ui.center(death_line(l, death, &s.players), cx - 300., cy + 34., 600., 24., GOLD);
        }
        ui.center(
            l.messages.respawn(l.decimal(p.respawn as f32 / HZ as f32)).to_string(),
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
        if let Some((bot, task, until)) = s.players.iter().find_map(|bot| {
            let (task, caller, until) = bot.assignment?;
            (caller == g.local && bot.alive()).then_some((bot, task, until))
        }) {
            ui.fill(24., 84., 205., 25., NAVY, 0.9);
            ui.center(
                format!("{} / {}  {}s", bot.name(), l.order(task), until.saturating_sub(s.tick).div_ceil(HZ)),
                24.,
                87.,
                205.,
                16.,
                GOLD,
            );
        }
        let hint = if s.practice {
            ui.fill(cx - 284., 85., 568., 64., NAVY, 0.92);
            let name = g.drill.name(g.mode, l).to_uppercase();
            let header = if g.touch.active {
                if g.demo { format!("{name}    /    {}", l.demo()) } else { name }
            } else if g.demo {
                l.messages.demo_keys(name).to_string()
            } else if g.drill == Drill::Free {
                l.messages.free_keys(name).to_string()
            } else {
                l.messages.drill_keys(name).to_string()
            };
            ui.center(header, cx - 284., 90., 568., 17., GOLD);
            ui.center(
                if g.cleared && g.touch.active && g.demo {
                    l.demo_touch_done()
                } else if g.cleared && g.touch.active {
                    l.touch_done()
                } else if g.cleared && g.drill == Drill::Skyway && g.demo {
                    l.dive_done()
                } else if g.cleared && g.demo {
                    l.demo_done()
                } else if g.cleared {
                    l.drill_done()
                } else {
                    g.drill.prompt(&g.game, g.touch.active, l)
                },
                cx - 284.,
                115.,
                568.,
                19.,
                if g.cleared { TIDE } else { WHITE },
            );
            ""
        } else if s.carrying(g.local) {
            if s.flags[p.team() as usize] == Flag::Home { l.carry() } else { l.carry_recover() }
        } else if s.holes[p.team() as usize] > 0 {
            let i = p.team() as usize;
            let seconds = (s.scores[i] as u32).div_ceil(HZ * s.holes[i] as u32);
            ui.fill(cx - 217., 85., 434., 31., NAVY, 0.91);
            ui.center(
                format!("{} {}   /   {seconds}s", s.holes[i], l.leak_time()),
                cx - 217.,
                89.,
                434.,
                18.,
                GOLD,
            );
            ""
        } else if s.mode == Mode::Flag && s.flags[p.team() as usize] != Flag::Home {
            l.missing()
        } else if g.startup < 7. {
            if s.mode == Mode::Core { l.attack_core() } else { l.attack_flag() }
        } else {
            ""
        };
        if !hint.is_empty() {
            let y = if s.mode == Mode::Flag { 98. } else { 85. };
            ui.fill(cx - 217., y, 434., 31., NAVY, 0.91);
            ui.center(hint, cx - 217., y + 4., 434., 18., WHITE);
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

fn mining_fraction(game: &rift_arena::Game, at: IVec3, progress: u16) -> f32 {
    (progress as f32 / (2. * game.mining_ticks(at) as f32)).min(1.)
}

fn core_break_bar(ui: &mut Screen, game: &rift_arena::Game, team: Team, x: f32) {
    let s = &game.state;
    if s.mode != Mode::Core || s.ended.is_some() {
        return;
    }
    let vents = s.arena.vents(team);
    // Mining is per player. Show the closest breach, even across different vents.
    let progress = s
        .players
        .iter()
        .filter_map(|p| {
            let at = p.mining?;
            (p.alive() && vents.contains(&at) && game.terrain.get(at).solid())
                .then(|| mining_fraction(game, at, p.progress))
        })
        .fold(0., f32::max);
    if progress > 0. {
        ui.plate(x, 3., 186., 15., NAVY);
        ui.plate(x + 3., 6., 180., 9., 0x30435a);
        ui.plate(x + 3., 6., 180. * (1. - progress), 9., GOLD);
    }
}

fn score(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    let cx = ui.w / 2.;
    let s = &g.game.state;
    let time = if s.practice {
        l.drill().into()
    } else {
        let t = ROUND_TICKS.saturating_sub(s.tick).div_ceil(HZ);
        format!("{:02}:{:02}", t / 60, t % 60)
    };
    ui.fill(cx - 239., 18., 478., 55., NAVY, 0.94);
    ui.center(time, cx - 50., 22., 100., 34., WHITE);
    for team in Team::ALL {
        let i = team as usize;
        let x = if i == 0 { cx - 239. } else { cx + 53. };
        core_break_bar(ui, &g.game, team, x);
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
        ui.bold(name, x + 15., 29., 68., 23., paint);
        ui.label(label, x + 83., 25., 88., 29., Face::Bold, WHITE, Justify::Right);
        if !s.practice && s.mode == Mode::Flag {
            let status = match s.flags[i] {
                Flag::Home => l.flag_home().to_string(),
                Flag::Held(id) => format!("{} {}", l.flag_held(), s.players[id].name()),
                Flag::Dropped(_, ticks) => format!("{}   {}s", l.flag_down(), (ticks as u32).div_ceil(HZ)),
            };
            ui.fill(x, 73., 186., 22., NAVY, 0.95);
            ui.center(status, x, 74., 186., 15., paint);
        }
        if !s.practice && s.mode == Mode::Core {
            for (j, at) in s.arena.vents(team).into_iter().enumerate() {
                let open = !g.game.terrain.get(at).solid();
                let (dx, dy) = [(5., 0.), (-5., 0.), (0., 5.), (0., -5.)][j];
                ui.plate(x + 81. + dx, 43. + dy, 4., 4., if open { GOLD } else { paint });
            }
        }
        if team == g.me().team() {
            ui.plate(x + 14., 21., if i == 0 { 37. } else { 48. }, 3., paint);
        }
    }
    ui.fill(24., 20., 205., 56., NAVY, 0.79);
    ui.icon(if s.mode == Mode::Core { Icon::Core } else { Icon::Flag }, 35., 30., 36.);
    ui.bold(l.mode(s.mode), 80., 24., 145., 20., WHITE);
    ui.text(
        match g.kind {
            Kind::Bots if g.touch.active => format!("{} / {}", l.offline(), l.skill(s.skill)),
            Kind::Practice if g.touch.active => l.practice().to_owned(),
            Kind::Bots => format!("{} / {}", l.skill(s.skill), l.offline_help()),
            Kind::Practice => l.practice_help().to_owned(),
            Kind::Online => l.messages.room_name(g.room.chars().take(12).collect::<String>()).to_string(),
        },
        80.,
        49.,
        145.,
        14.,
        SOFT,
    );
}

// Reserve objective and fuse space before drawing lower-priority nameplates.
fn label_slot(occupied: &mut Vec<Rect>, x: f32, y: f32, width: f32, height: f32, h: f32) -> Option<f32> {
    for step in [0., 1., -1., 2., -2., 3., -3.] {
        let top = y + step * (height + 3.);
        let area = Rect::new(x, top, x + width, top + height);
        if top >= 132. && top + height < h - 126. && occupied.iter().all(|r| r.intersect(area).is_empty()) {
            occupied.push(area);
            return Some(top);
        }
    }
    None
}

fn markers(ui: &mut Screen, g: &Session, eye: &Transform, lens: &Projection) {
    let l = &g.lang;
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
    let mut occupied = Vec::<Rect>::new();
    if g.callout.1 > 0. {
        occupied.push(Rect::new(w / 2. - 148., h / 2. - 121., w / 2. + 148., h / 2. - 79.));
    }
    // Keep the fuse visible even during the two-charge training drill.
    for charge in s.shots.iter().filter(|shot| shot.kind == rift_arena::ShotKind::Tnt) {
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
        let (label, paint) = if wet { (l.wet(), TIDE) } else { (l.tnt(), FLARE) };
        let tenths = (10 * charge.fuse as u32).div_ceil(HZ);
        let x = screen.x - 37.;
        let Some(y) = label_slot(&mut occupied, x, screen.y.max(175.) - 28., 74., 24., h) else {
            continue;
        };
        ui.fill(x, y, 74., 24., NAVY, 0.93);
        ui.center(format!("{label}  {}s", l.decimal(tenths as f32 / 10.)), x, y + 2., 74., 15., paint);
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
            ui.center(l.messages.guard_hp(guard.hp).to_string(), x, y + 1., 84., 15., WHITE);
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
            if let Some(by) = label_slot(&mut occupied, bx, by, 150., 33., h) {
                ui.fill(bx, by, 150., 33., NAVY, 0.9);
                ui.icon(Icon::Iron, bx + 5., by + 1., 30.);
                ui.bold(l.mine_iron(), bx + 41., by + 7., 106., 16., WHITE);
                ui.plate(bx + 62., by + 31., 26., 3., GOLD);
            }
        }
    }
    let mut mark = |team: Team, label: &str, target: Vec3, lift: f32, offset: f32| {
        let (at, screen) = project(target + Vec3::Y * lift);
        let distance = g.me().pos.distance(target).round() as i32;
        let marker_color = accent(team);
        if at.z < -0.5 && screen.x > 58. && screen.x < ui.w - 58. && screen.y > 173. && screen.y < ui.h - 130.
        {
            let Some(y) = label_slot(&mut occupied, screen.x - 50., screen.y - 54., 100., 54., h) else {
                return;
            };
            let screen = vec2(screen.x, y + 54.);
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
        mark(enemy, l.core(), s.arena.home(enemy), 5.25, 0.);
        if s.holes[own as usize] > 0
            && let Some(at) = s
                .arena
                .vents(own)
                .into_iter()
                .filter(|&v| !g.game.terrain.get(v).solid())
                .min_by_key(|&v| (world::center(v).distance_squared(g.me().pos) * 100.) as i32)
        {
            mark(own, l.repair(), world::center(at), 0.4, -76.);
        }
    } else {
        if !s.carrying(g.local) {
            let task = if matches!(s.flags[enemy as usize], Flag::Held(_)) { l.escort() } else { l.flag() };
            mark(enemy, task, s.flag_pos(enemy), 4.4, 0.);
        }
        if s.flags[own as usize] != Flag::Home {
            mark(own, l.recover(), s.flag_pos(own), 4.4, -76.);
        } else if s.carrying(g.local) {
            mark(own, l.base(), s.arena.home(own), 4.4, 0.);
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
        let area = Rect::new(screen.x - 59., screen.y - 2., screen.x + 35., screen.y + 26.);
        if screen.y < 130.
            || (p.team() == own && !s.carrying(p.id) && !(2.5..16.).contains(&at.length()))
            || occupied.iter().any(|r| !r.intersect(area).is_empty())
        {
            continue;
        }
        if !g.game.terrain.visible(eye.translation, p.eye()) {
            continue;
        }
        occupied.push(area);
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
    if g.confirm > 0. {
        // Four diagonal ticks contract toward the reticle without covering the target.
        for (dx, dy) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
            for (size, color) in [(4., NAVY), (2., WHITE)] {
                for step in 0..5 {
                    let d = 6. + 4. * g.confirm + step as f32;
                    ui.fill(x + dx * d - size / 2., y + dy * d - size / 2., size, size, color, g.confirm);
                }
            }
        }
    }
    let progress = if let Some(at) = p.mining {
        Some(mining_fraction(&g.game, at, p.progress))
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
    let l = &g.lang;
    let (x, y) = (ui.w / 2. - 277., ui.h - 88.);
    let p = g.me();
    let current = g.input.item;
    let cannon = g.game.state.nearby_cannon(g.local, &g.game.terrain).map(|i| &g.game.state.cannons[i]);
    let timer;
    let guide = match current {
        Item::Tnt if p.tnt == 0 => {
            let period = 7 * HZ;
            timer = format!("{} {}s", l.next_tnt(), (period - g.game.state.tick % period).div_ceil(HZ));
            &timer
        }
        Item::Ladder if g.touch.active && p.pack.ladders == 0 => {
            timer = l.messages.make_eight(l.ladders().to_lowercase(), 4u16).to_string();
            &timer
        }
        Item::Stair if g.touch.active && p.pack.stairs == 0 => {
            timer = l.messages.make_eight(l.stairs().to_lowercase(), 8u16).to_string();
            &timer
        }
        Item::Button if g.touch.active && p.pack.buttons == 0 => {
            timer = l.messages.make_eight(l.buttons().to_lowercase(), 2u16).to_string();
            &timer
        }
        Item::Bucket if g.touch.active && p.refill > 0 => l.tap_refill(),
        Item::Blade | Item::Axe if g.touch.active && p.dive > 0 => l.critical_touch(),
        Item::Blade if g.touch.active => l.sword_touch(),
        Item::Axe if g.touch.active => l.axe_touch(),
        Item::Bow if g.touch.active => l.bow_touch(),
        Item::Bucket if g.touch.active => l.bucket_touch(),
        Item::Tnt if cannon.is_some_and(|c| c.reload > 0) => l.reloading(),
        Item::Tnt if cannon.is_some() && g.touch.active => l.cannon_touch(),
        Item::Tnt if cannon.is_some() => l.cannon_key(),
        _ if cannon.is_some() && !g.touch.active => l.near_gun(),
        _ if cannon.is_some() => l.near_gun_touch(),
        Item::Tnt if g.touch.active => l.tnt_touch(),
        Item::Brick if g.touch.active => l.brick_touch(),
        Item::Ladder if g.touch.active => l.ladder_touch(),
        Item::Stair if g.touch.active => l.stair_touch(),
        Item::Button if g.touch.active => l.button_touch(),
        Item::Blade | Item::Axe if p.dive > 0 => l.critical(),
        _ if p.dive > 0 => l.critical_switch(),
        Item::Blade if p.pack.blade => l.iron_sword_tip(),
        Item::Axe if p.pack.axe => l.iron_axe_tip(),
        Item::Blade => l.sword_tip(),
        Item::Axe => l.axe_tip(),
        Item::Bow => l.bow_tip(),
        Item::Brick => l.brick_tip(),
        Item::Bucket if p.refill > 0 => l.refill(),
        Item::Bucket => l.bucket_tip(),
        Item::Tnt => l.tnt_tip(),
        Item::Ladder if p.pack.ladders == 0 => l.craft_ladder(),
        Item::Stair if p.pack.stairs == 0 => l.craft_stair(),
        Item::Button if p.pack.buttons == 0 => l.craft_button(),
        Item::Ladder => l.ladder_tip(),
        Item::Stair => l.stair_tip(),
        Item::Button => l.button_tip(),
    };
    ui.fill(x - 5., y - 5., 564., 69., NAVY, 0.91);
    for (i, item) in g.belt.into_iter().enumerate() {
        let sx = x + 62. * i as f32;
        let selected = item == current;
        let col = if selected { GOLD } else { 0x576880 };
        ui.fill(sx, y, 58., 58., col, if selected { 1. } else { 0.72 });
        ui.plate(sx + 2., y + 2., 54., 54., if selected { 0x3b4050 } else { PANEL });
        let icon = match item {
            Item::Blade if p.pack.blade => Icon::IronBlade,
            Item::Axe if p.pack.axe => Icon::IronAxe,
            Item::Bucket if p.refill > 0 => Icon::EmptyBucket,
            _ => ICONS[item as usize],
        };
        let empty = (item == Item::Tnt && p.tnt == 0)
            || matches!(item, Item::Ladder if p.pack.ladders == 0)
            || matches!(item, Item::Stair if p.pack.stairs == 0)
            || matches!(item, Item::Button if p.pack.buttons == 0);
        ui.image(icon, sx + 9., y + 9., 41., 41., Color::WHITE.with_alpha(if empty { 0.41 } else { 1. }));
        ui.bold(format!("{}", (i + 1) % 10), sx + 5., y + 1., 22., 15., if selected { GOLD } else { SOFT });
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
        ui.bold(l.craft(), right + 16., y - 1., 96., 26., GOLD);
    } else {
        ui.key("E", right + 12., y + 1., 27.);
        ui.bold(l.craft(), right + 48., y + 1., 65., 21., GOLD);
    }
    ui.icon(Icon::Iron, right + 114., y - 3., 33.);
    ui.bold(l.messages.iron_cost(p.pack.iron).to_string(), right + 151., y + 2., 72., 19., WHITE);
    ui.plate(right + 12., y + 33., 200., 1., 0x445571);
    let status = if p.pack.plate { l.armor_status() } else { l.no_armor() };
    ui.image(
        Icon::Plate,
        right + 13.,
        y + 36.,
        25.,
        25.,
        Color::WHITE.with_alpha(if p.pack.plate { 1. } else { 0.55 }),
    );
    ui.text(status, right + 47., y + 38., 172., 16., if p.pack.plate { WHITE } else { SOFT });
    let height = (p.pos.y - world::DECK as f32 - 1.).round() as i32;
    if height > 2 {
        ui.fill(right + 64., y - 40., 160., 26., NAVY, 0.91);
        ui.center(
            l.messages.height(height).to_string(),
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
        let bounce = if g.heal > 0. && i == (halves - 1) / 2 {
            (g.heal * std::f32::consts::PI).sin() * 7.
        } else if i % 2 == 0 {
            g.hurt * 4.
        } else {
            0.
        };
        ui.icon(icon, x + 29.4 * i as f32, y - 42. - bounce, 31.);
    }
    let left = 28.;
    ui.fill(left, y - 8., 224., 75., NAVY, 0.91);
    ui.icon(Icon::Shield, left + 11., y + 1., 31.);
    ui.bold(l.shield(), left + 49., y + 3., 96., 21., WHITE);
    ui.bold(p.team().name().to_uppercase(), left + 149., y + 3., 72., 21., accent(p.team()));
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
            (l.guarding().to_owned(), GOLD)
        } else {
            (l.messages.shield_lock(l.decimal(p.shield_lock as f32 / HZ as f32)).to_string(), FLARE)
        };
        ui.fill(left, y - 40., 145., 26., NAVY, 0.91);
        ui.icon(Icon::Shield, left + 6., y - 38., 22.);
        ui.center(text, left + 29., y - 37., 110., 16., paint);
    } else if p.immunity > 0 && !g.game.state.practice {
        ui.fill(left, y - 40., 170., 26., NAVY, 0.91);
        ui.center(l.protection(), left, y - 37., 170., 16., TIDE);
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
            Item::Axe if b == Block::Button && g.touch.active => l.remove_touch(),
            Item::Axe if b == Block::Button => l.remove(),
            Item::Axe if b == Block::Iron => l.iron_block(),
            Item::Axe if b == Block::Bedrock => l.bedrock(),
            Item::Axe if !b.breakable() || b.seal() && b.team() == Some(p.team()) => l.protected(),
            Item::Axe if g.arena.defense_floor(h.voxel) => l.expose(),
            Item::Brick | Item::Stair | Item::Ladder if guarded => l.clear_button(),
            Item::Button if b == Block::Button => l.active_button(),
            Item::Button if b != Block::Bedrock => l.dig(),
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
    let l = &g.lang;
    let x = ui.w * 0.5 - 406.;
    let rows = g.roster_rows().clamp(4, Session::ROSTER_ROWS);
    let step = if rows <= 8 {
        48.
    } else if g.touch.active {
        28.
    } else {
        32.
    };
    let height = 184. + rows as f32 * step;
    let y = (ui.h - height) * 0.5 + if g.touch.active { 20. } else { 0. };
    ui.fill(x, y, 812., height, NAVY, 0.97);
    if g.roster_pages() > 1 {
        ui.center(
            l.messages.page(g.roster_page + 1, g.roster_pages()).to_string(),
            x + 320.,
            y + 18.,
            172.,
            21.,
            GOLD,
        );
        if g.touch.active {
            ui.button_label(Action::RosterPage, l.next_page(), x + 600., y + 11., 180.);
        } else {
            ui.bold(l.scroll(), x + 586., y + 21., 210., 17., SOFT);
        }
    }
    ui.title(l.teams(), x + 27., y + 9., 220., 38., WHITE);
    if g.kind != Kind::Practice && g.game.state.players.iter().any(|p| p.bot && p.team() == g.me().team()) {
        for (i, task) in rift_arena::TeamOrder::ALL.into_iter().enumerate() {
            let bx = x + 176. + i as f32 * 114.;
            if g.touch.active {
                ui.button_label(Action::Order(task), l.order(task), bx, y + height - 46., 110.);
            } else {
                ui.center(format!("{}  {}", i + 1, l.order(task)), bx, y + height - 31., 110., 17., GOLD);
            }
        }
    }
    for team in Team::ALL {
        let bx = x + 26. + team as usize as f32 * 388.;
        ui.plate(bx, y + 74., 365., 3., accent(team));
        ui.bold(team.name().to_uppercase(), bx, y + 84., 165., 21., accent(team));
        ui.bold(
            if g.mode == Mode::Core { l.core_columns() } else { l.columns() },
            bx + 181.,
            y + 87.,
            180.,
            16.,
            SOFT,
        );
        let mut players: Vec<_> =
            g.game.state.players.iter().filter(|p| !p.vacant && p.team() == team).collect();
        players.sort_by_key(|p| (p.id != g.local, !g.game.state.carrying(p.id), p.assignment.is_none()));
        for (i, p) in players
            .into_iter()
            .skip(g.roster_page * Session::ROSTER_ROWS)
            .take(Session::ROSTER_ROWS)
            .enumerate()
        {
            let by = y + 123. + i as f32 * step;
            ui.plate(bx, by, 365., step - 3., PANEL);
            let by = by + (step - 48.) * 0.5;
            let guard = g.kind == Kind::Practice && p.id != g.local;
            ui.bold(if guard { l.guard_name() } else { p.name() }, bx + 12., by + 8., 90., 21., WHITE);
            ui.bold(
                if p.id == g.local {
                    l.you_tag()
                } else if guard {
                    l.drill()
                } else if g.game.state.carrying(p.id) {
                    l.flag()
                } else if let Some((task, _, _)) = p.assignment {
                    l.order(task)
                } else if p.bot {
                    l.bot()
                } else {
                    l.live()
                },
                bx + 107.,
                by + 10.,
                64.,
                16.,
                accent(team),
            );
            let stats = if g.mode == Mode::Core {
                [p.kills, p.drain, p.repairs]
            } else {
                [p.kills, p.deaths, p.captures]
            };
            for (i, stat) in stats.into_iter().enumerate() {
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

    fn labels(ui: &Screen) -> Vec<&str> {
        ui.elements
            .iter()
            .filter_map(|e| match &e.kind {
                Graphic::Text(s, ..) => Some(s.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn only_the_recovering_heart_rises_during_healing() {
        let mut g = Session::new(&Options::default());
        g.game.state.players[g.local].hp = 65;
        g.heal = 0.5;
        let mut ui = Screen::new(&Window::default(), None);
        belt(&mut ui, &g);
        let hearts: Vec<_> = ui
            .elements
            .iter()
            .filter_map(|e| match e.kind {
                Graphic::Image(Icon::Heart | Icon::HalfHeart | Icon::EmptyHeart) => Some(e.rect.min.y),
                _ => None,
            })
            .collect();
        assert_eq!(hearts.len(), 10);
        assert!(hearts[6] < hearts[0]);
        assert!(hearts.iter().enumerate().all(|(i, &y)| i == 6 || y == hearts[0]));
    }

    #[test]
    fn touch_hints_explain_empty_slots_and_offer_orders() {
        let mut g = Session::new(&Options::default());
        g.lang = crate::locale::Texts::new("en");
        g.page = Page::Play;
        g.touch.active = true;
        g.input.item = Item::Ladder;
        let mut ui = Screen::new(&Window::default(), None);
        belt(&mut ui, &g);
        assert!(labels(&ui).iter().any(|s| s.contains("Craft 8 ladders")));
        g.game.state.players[g.local].tnt = 0;
        g.game.state.tick = HZ * 6;
        g.input.item = Item::Tnt;
        belt(&mut ui, &g);
        assert!(labels(&ui).iter().any(|s| s.contains("Next charge in 1s")));
        roster(&mut ui, &g);
        for task in rift_arena::TeamOrder::ALL {
            assert!(ui.spots.iter().any(|(_, a)| *a == Action::Order(task)));
        }
    }

    #[test]
    fn objective_labels_clear_each_other_and_the_fuse() {
        let mut occupied = vec![Rect::new(580., 260., 660., 285.)];
        for _ in 0..2 {
            assert!(label_slot(&mut occupied, 570., 250., 100., 54., 760.).is_some());
        }
        for (i, a) in occupied.iter().enumerate() {
            assert!(occupied[i + 1..].iter().all(|b| a.intersect(*b).is_empty()));
        }
    }

    #[test]
    fn remote_core_break_bars_shrink_and_clear_independently() {
        let mut g = Session::new(&Options::default());
        let tide = g.game.state.arena.vents(Team::Tide);
        let flare = g.game.state.arena.vents(Team::Flare);
        let ui = Screen::new(&Window::default(), None);
        let cx = ui.w / 2.;
        let left = |width| ui.area(cx - 236., 6., width, 9.);
        let right = |width| ui.area(cx + 56., 6., width, 9.);
        let bars = |g: &Session| {
            let mut ui = Screen::new(&Window::default(), None);
            score(&mut ui, g);
            ui.elements
                .iter()
                .filter(|e| e.color == color(GOLD) && e.rect.max.y < 18. * ui.scale)
                .map(|e| e.rect)
                .collect::<Vec<_>>()
        };

        assert!(bars(&g).is_empty());
        let half = g.game.mining_ticks(tide[0]);
        for (id, at, progress) in [(1, tide[0], half), (2, flare[1], half), (3, tide[2], 2)] {
            let p = &mut g.game.state.players[id];
            p.mining = Some(at);
            p.progress = progress;
        }
        assert_eq!(bars(&g), [left(90.), right(90.)]);
        g.game.state.players[1].progress += 14;
        g.game.state.players[2].mining = None;
        assert_eq!(bars(&g), [left(180. * (1. - (half + 14) as f32 / (2 * half) as f32))]);
        g.game.state.players[1].hp = 0;
        g.game.state.players[3].mining = Some(IVec3::ZERO);
        assert!(bars(&g).is_empty());
    }

    #[test]
    fn core_results_show_effective_damage_and_repairs() {
        let mut g = Session::new(&Options::default());
        g.lang = crate::locale::Texts::new("en");
        g.game.state.ended = Some(0);
        let p = &mut g.game.state.players[g.local];
        p.deaths = 1;
        p.drain = 320;
        p.repairs = 2;
        let mut ui = Screen::new(&Window::default(), None);
        hud(&mut ui, &g, &Transform::default(), &Projection::default());
        let text = labels(&ui).join(" ");
        assert!(text.contains("320 drained") && text.contains("2 repaired"));
        assert!(!text.contains("1 deaths") && !text.contains("captures"));
    }

    #[test]
    fn rig_timers_distinguish_the_short_wet_fuse_from_the_dry_payload() {
        let mut g = Session::new(&Options::default());
        g.lang = crate::locale::Texts::new("en");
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
