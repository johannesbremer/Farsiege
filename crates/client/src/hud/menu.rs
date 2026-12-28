use super::*;
use crate::{
    practice::Drill,
    session::{Field, Kind},
};
use rift_arena::{BotSkill, Mode};

pub(super) fn game_version() -> &'static str {
    option_env!("RIFTWARD_UPDATE_VERSION")
        .or(option_env!("RELEASE_VERSION"))
        .unwrap_or(env!("CARGO_PKG_VERSION"))
}

fn info(ui: &mut Screen, g: &Session, x: f32) {
    let hover = ui.button(Action::Info, x, 28., 44., 44.);
    ui.plate(
        x,
        28.,
        44.,
        44.,
        if g.show_info {
            GOLD
        } else if hover {
            0x335675
        } else {
            PANEL
        },
    );
    ui.center("i", x, 32., 44., 28., if g.show_info { NAVY } else { WHITE });
    let left = ui.w - 369.;
    if g.show_info {
        ui.plate(left, 82., 340., 64., NAVY);
        ui.plate(left, 82., 340., 3., GOLD);
        ui.icon(Icon::Logo, left + 14., 96., 36.);
        ui.bold("RIFTWARD", left + 62., 102., 137., 21., WHITE);
        ui.center(format!("v{}", game_version()), left + 202., 102., 128., 21., TIDE);
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    update_controls(ui, g, x, left);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn update_controls(ui: &mut Screen, g: &Session, info_x: f32, left: f32) {
    use crate::updater::Updater;
    let l = &g.lang;
    let (label, action) = match &g.updater {
        Updater::Available(_) => (l.update_restart(), Some(Action::InstallUpdate)),
        Updater::Failed(_) => (l.update_retry(), Some(Action::InstallUpdate)),
        Updater::RestartRequired => (l.restart_required(), None),
        Updater::Checking(_) if g.show_info => (l.checking_updates(), None),
        Updater::UpToDate | Updater::CheckFailed if g.show_info => {
            (l.check_updates(), Some(Action::CheckUpdates))
        }
        _ => return,
    };
    let (x, y, width) = if g.show_info {
        let status = match &g.updater {
            Updater::Available(tag) | Updater::Failed(tag) => Some((tag.as_str(), GOLD)),
            Updater::UpToDate => Some((l.up_to_date(), TIDE)),
            Updater::CheckFailed => Some((l.check_failed(), 0xffb49a)),
            _ => None,
        };
        let y = if status.is_some() { 178. } else { 146. };
        ui.plate(left, 146., 340., y - 146. + 58., NAVY);
        if let Some((text, color)) = status {
            ui.center(text, left + 12., 144., 316., 18., color);
        }
        (left + 14., y, 312.)
    } else {
        // Keep automatic update offers visible even when the panel is closed.
        (info_x - 296., 28., 286.)
    };
    let hover = action.is_some_and(|a| ui.button(a, x, y, width, 44.));
    ui.plate(
        x,
        y,
        width,
        44.,
        if hover {
            WHITE
        } else if action.is_some() {
            GOLD
        } else {
            PANEL
        },
    );
    ui.center(label, x + 10., y + 8., width - 20., 21., if action.is_some() { NAVY } else { WHITE });
}

pub(super) fn lobby(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    ui.image(Icon::Shade, 0., 0., (ui.w * 0.68).max(810.), ui.h, Color::WHITE);
    ui.image(Icon::Fade, 0., ui.h - 165., ui.w, 165., Color::WHITE);
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if matches!(g.updater, crate::updater::Updater::Installing(..)) {
        ui.fill(0., 0., ui.w, ui.h, NAVY, 0.7);
        ui.center(l.updating(), ui.w / 2. - 300., ui.h / 2. - 20., 600., 32., GOLD);
        return;
    }
    let x = (ui.w * 0.058).max(62.);
    let y = (ui.h - 760.) * 0.46;
    let width = 460.;
    let language_x = ui.w - 205.;
    let hover = ui.button(Action::Language, language_x, 28., 176., 44.);
    ui.plate(language_x, 28., 176., 44., if hover { 0x335675 } else { PANEL });
    if !g.touch.active {
        ui.key("L", language_x + 9., 37., 26.);
    }
    ui.center(l.name(), language_x + 32., 36., 116., 21., if hover { GOLD } else { WHITE });
    ui.center(">", language_x + 145., 36., 26., 21., TIDE);
    info(ui, g, language_x - 54.);
    if !g.show_info {
        let label = g.default_name.as_ref().map_or_else(
            || l.default_name().to_owned(),
            |n| format!("{}  /  {}", l.default_name(), n.as_str()),
        );
        ui.button_label(Action::Rename, &label, ui.w - 369., 82., 340.);
    }
    ui.icon(Icon::Logo, x - 4., y + 67., 82.);
    ui.title("RIFTWARD", x + 86., y + 45., 500., 101., 0x142334);
    ui.title("RIFTWARD", x + 86., y + 40., 500., 101., WHITE);

    ui.bold(l.game_mode(), x, y + 197., 130., 18., GOLD);
    ui.fill(x + 138., y + 208., 322., 1., 0xb1c3d4, 0.32);
    for (i, (mode, icon, name)) in
        [(Mode::Core, Icon::Core, l.mode_core()), (Mode::Flag, Icon::Flag, l.mode_flag())]
            .into_iter()
            .enumerate()
    {
        let bx = x + 235. * i as f32;
        let by = y + 231.;
        let on = ui.button(Action::Mode(mode), bx, by, 225., 79.);
        let active = mode == g.mode;
        ui.fill(
            bx,
            by,
            225.,
            79.,
            if active { GOLD } else { 0x6a829b },
            if active || on { 1. } else { 0.53 },
        );
        ui.fill(
            bx + 2.,
            by + 2.,
            221.,
            75.,
            if on {
                0x2c475e
            } else if active {
                0x22334b
            } else {
                NAVY
            },
            1.,
        );
        if active {
            ui.plate(bx, by + 75., 225., 4., GOLD);
        }
        ui.icon(icon, bx + 13., by + 16., 46.);
        ui.bold(
            name,
            bx + 68.,
            by + 24.,
            148.,
            if i == 0 { 25. } else { 23. },
            if active { GOLD } else { WHITE },
        );
    }
    let rules = match g.mode {
        Mode::Core => [l.core_attack(), l.core_defense()],
        Mode::Flag => [l.flag_attack(), l.flag_defense()],
    };
    ui.text(rules[0], x, y + 330., 460., 19., WHITE);
    ui.text(rules[1], x, y + 355., 460., 19., 0xc3d3e2);
    let tab_y = y + 415.;
    ui.fill(x, tab_y + 42., width, 2., 0x63809c, 0.5);
    for (k, name, dx, w) in [
        (Kind::Bots, l.offline_tab(), 0., 132.),
        (Kind::Online, l.multiplayer(), 132., 190.),
        (Kind::Practice, l.training(), 322., 138.),
    ] {
        let on = ui.button(Action::Kind(k), x + dx, tab_y - 2., w, 47.);
        let active = k == g.kind;
        if active {
            ui.fill(x + dx, tab_y - 2., w, 46., 0x35d5eb, 0.11);
            ui.plate(x + dx, tab_y + 41., w, 3., TIDE);
        }
        ui.center(
            name,
            x + dx,
            tab_y + 6.,
            w,
            21.,
            if active {
                TIDE
            } else if on {
                WHITE
            } else {
                0xc2d1e4
            },
        );
    }
    if g.kind == Kind::Online {
        for (i, (field, label, value)) in
            [(Field::Room, l.room(), &g.room), (Field::Server, l.server(), &g.server)].into_iter().enumerate()
        {
            let fy = y + 466. + i as f32 * 34.;
            let active = g.editing == Some(field);
            let on = ui.button(Action::Edit(field), x + 70., fy, 390., 31.);
            ui.bold(label, x, fy + 4., 66., 17., if active { GOLD } else { SOFT });
            ui.plate(x + 70., fy, 390., 31., if on || active { 0x32516c } else { PANEL });
            if !cfg!(target_arch = "wasm32") {
                let caret = g.caret.min(value.len());
                let start = if active && !g.selected { caret.saturating_sub(37) } else { 0 };
                let mut text: String = value.chars().skip(start).take(42).collect();
                if active && !g.selected && g.startup.fract() < 0.5 {
                    text.insert(caret - start, '|');
                }
                if start > 0 {
                    text.insert(0, '…');
                }
                if value.len() > start + 42 {
                    text.push('…');
                }
                ui.text(text, x + 78., fy + 5., 375., 15., if active && g.selected { GOLD } else { WHITE });
                let over = ui.button(Action::Paste(field), x + 465., fy, 68., 31.);
                ui.plate(x + 465., fy, 68., 31., if over { 0x32516c } else { PANEL });
                ui.center(l.paste(), x + 465., fy + 5., 68., 15., TIDE);
            }
            if field == Field::Server {
                let dx = x + 538.;
                let over = ui.button(Action::DefaultServer, dx, fy, 86., 31.);
                ui.plate(dx, fy, 86., 31., if over { 0x32516c } else { PANEL });
                ui.center(l.default_server(), dx, fy + 5., 86., 15., GOLD);
            }
            ui.plate(x + 70., fy + 29., 390., 2., if active { GOLD } else { SOFT });
        }
    } else if g.kind == Kind::Practice {
        for (i, d) in Drill::ALL.into_iter().enumerate() {
            let sx = x + 93. * (i % 5) as f32;
            let sy = y + 468. + 41. * (i / 5) as f32;
            let on = ui.button(Action::Drill(d), sx, sy, 88., 36.);
            ui.fill(sx, sy, 88., 36., if on { 0x335675 } else { PANEL }, 0.98);
            ui.center(d.name(g.mode, l), sx, sy + 7., 88., 17., if g.drill == d { GOLD } else { WHITE });
            if g.drill == d {
                ui.plate(sx, sy + 34., 88., 2., GOLD);
            }
        }
    } else {
        let n = g.arena.slots() / 2;
        ui.text(
            if g.skill == BotSkill::Off {
                l.no_bots().to_owned()
            } else {
                l.messages.offline_summary(n, 2 * n - 1).to_string()
            },
            x,
            y + 485.,
            460.,
            18.,
            0xd3e0ee,
        );
    }
    if !g.notice.is_empty() {
        ui.label(&g.notice, x, y + 532., 620., 15., Face::Body, 0xffb49a, Justify::Left);
    }
    let by = y + 566.;
    let on = ui.button(Action::Start, x, by, width, 70.);
    ui.plate(x, by + 5., width, 68., 0xab601c);
    ui.plate(x, by, width, 68., if on { 0xffdd82 } else { GOLD });
    ui.plate(x, by, width, 3., 0xffe6a0);
    ui.icon(Icon::Play, x + 21., by + 20., 28.);
    ui.title(
        match g.kind {
            Kind::Bots => l.play_offline(),
            Kind::Online => l.join_room(),
            Kind::Practice => l.start_practice(),
        },
        x + 63.,
        by + 9.,
        304.,
        39.,
        NAVY,
    );
    ui.fill(x + width - 85., by + 19., 65., 30., 0x562b16, 0.19);
    ui.center(if g.touch.active { l.tap() } else { l.enter() }, x + width - 85., by + 22., 65., 18., NAVY);
    let foot_y = ui.h - 64.;
    ui.key(if g.touch.active { "?" } else { "F1" }, x, foot_y, 33.);
    let guide = ui.button(Action::Guide, x, foot_y - 8., 130., 42.);
    ui.bold(l.guide(), x + 43., foot_y + 1., 119., 18., if guide { GOLD } else { WHITE });
    let sound = ui.button(Action::Sound, x + 166., foot_y - 8., 123., 42.);
    ui.icon(if g.muted { Icon::Mute } else { Icon::Sound }, x + 166., foot_y + 1., 23.);
    ui.bold(
        if !g.audio_available {
            l.no_audio()
        } else if g.muted {
            l.sound_off()
        } else {
            l.sound_on()
        },
        x + 198.,
        foot_y + 1.,
        108.,
        18.,
        if sound { GOLD } else { WHITE },
    );
    if !cfg!(any(target_arch = "wasm32", target_os = "ios", target_os = "android")) {
        let quit = ui.button(Action::Quit, x + 320., foot_y - 8., 72., 42.);
        ui.bold(l.quit(), x + 322., foot_y + 1., 83., 18., if quit { GOLD } else { SOFT });
    }
    let on = ui.button(Action::TouchMode(!g.touch.active), x + 411., foot_y - 12., 166., 50.);
    ui.fill(x + 411., foot_y - 12., 166., 50., if g.touch.active { 0x175466 } else { PANEL }, 0.95);
    ui.center(
        if g.touch.active { l.touch_on() } else { l.touch_off() },
        x + 411.,
        foot_y,
        166.,
        18.,
        if on {
            GOLD
        } else if g.touch.active {
            TIDE
        } else {
            WHITE
        },
    );
    let left = ui.w - 569.;
    let top = foot_y - 118.;
    if g.kind != Kind::Practice {
        let y = top - 82.;
        ui.fill(left, y, 540., 74., NAVY, 0.95);
        ui.bold(l.bots(), left + 14., y + 23., 44., 20., GOLD);
        if !g.touch.active {
            ui.key("B", left + 62., y + 24., 27.);
        }
        for (i, skill) in BotSkill::ALL.into_iter().enumerate() {
            let x = left + 99. + i as f32 * 109.;
            let hover = ui.button(Action::Skill(skill), x, y + 10., 104., 54.);
            let active = skill == g.skill;
            ui.plate(
                x,
                y + 10.,
                104.,
                54.,
                if active {
                    GOLD
                } else if hover {
                    0x335675
                } else {
                    PANEL
                },
            );
            ui.center(l.skill(skill), x, y + 24., 104., 20., if active { NAVY } else { WHITE });
        }
        if g.kind == Kind::Online {
            ui.fill(left, y - 32., 540., 32., NAVY, 0.95);
            ui.text(l.room_bots(), left + 14., y - 28., 512., 17., SOFT);
        }
    }
    ui.fill(left, top, 540., 162., NAVY, 0.93);
    ui.image(Icon::Marker, left + 12., top + 8., 23., 23., color(GOLD));
    ui.bold(l.map_title(), left + 42., top + 9., 52., 18., GOLD);
    let subtitle = match g.arena {
        rift_arena::Arena::Sunvault => l.sunvault().into(),
        rift_arena::Arena::Breakwater => l.breakwater().into(),
        arena => l.messages.void_size(2 * arena.front() - 1).to_string(),
    };
    ui.text(subtitle, left + 98., top + 9., 389., 17., WHITE);
    if !g.touch.active {
        ui.key("V", left + 494., top + 6., 32.);
    }
    for (i, arena) in rift_arena::Arena::ALL.into_iter().enumerate() {
        let bx = left + 10. + (i % 4) as f32 * 131.;
        let by = top + 39. + (i / 4) as f32 * 59.;
        let on = ui.button(Action::Arena(arena), bx, by, 126., 54.);
        let selected = arena == g.arena;
        ui.plate(
            bx,
            by,
            126.,
            54.,
            if selected {
                GOLD
            } else if on {
                0x335675
            } else {
                PANEL
            },
        );
        ui.center(arena.label().to_uppercase(), bx, by + 3., 126., 21., if selected { NAVY } else { WHITE });
        let n = arena.slots() / 2;
        ui.center(format!("{n}v{n}"), bx, by + 28., 126., 17., if selected { NAVY } else { TIDE });
    }
}

pub(super) fn connecting(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.8);
    let (x, y) = ((ui.w - 480.) / 2., ui.h / 2.);
    ui.icon(Icon::Logo, x + 196., y - 158., 88.);
    ui.center(l.connecting(), x, y - 58., 480., 48., GOLD);
    ui.center(format!("{}    /    {}", g.arena.label(), l.mode(g.mode)), x, y + 4., 480., 22., WHITE);
    ui.center(l.messages.room_name(&g.room).to_string(), x, y + 36., 480., 19., SOFT);
    ui.button_label(Action::Back, l.cancel(), x + 135., y + 81., 210.);
}

pub(super) fn pause(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.78);
    let x = (ui.w - 396.) / 2.;
    let y = (ui.h - 607.) / 2.;
    ui.plate(x - 30., y - 20., 456., 648., NAVY);
    ui.plate(x - 30., y - 20., 456., 4., GOLD);
    let online = g.kind == Kind::Online;
    ui.title(if online { l.match_menu() } else { l.paused() }, x, y + 3., 396., 57., WHITE);
    ui.text(
        if online { l.still_live().into() } else { format!("{}   /   {}", l.offline(), g.arena.label()) },
        x,
        y + 76.,
        396.,
        18.,
        SOFT,
    );
    ui.button_label(Action::Back, l.resume(), x, y + 121., 396.);
    ui.button_label(Action::Guide, l.guide(), x, y + 174., 396.);
    ui.bold(if g.touch.active { l.aim_speed() } else { l.mouse_speed() }, x, y + 250., 216., 21., WHITE);
    ui.button_label(Action::Sensitivity(-1), "-", x + 222., y + 241., 53.);
    ui.center(g.sensitivity.to_string(), x + 276., y + 249., 65., 22., GOLD);
    ui.button_label(Action::Sensitivity(1), "+", x + 343., y + 241., 53.);
    if g.audio_available {
        ui.button_label(Action::Sound, if g.muted { l.sound_off() } else { l.sound_on() }, x, y + 305., 396.);
    } else {
        ui.center(l.flatpak(), x, y + 314., 396., 20., SOFT);
    }
    ui.button_label(Action::SwapWeapons, l.swap_slots(), x, y + 358., 222.);
    for slot in 1..=2 {
        let sx = x + 238. + (slot - 1) as f32 * 83.;
        ui.bold((slot + 1).to_string(), sx, y + 366., 22., 21., GOLD);
        ui.icon(ICONS[g.belt[slot] as usize], sx + 24., y + 361., 38.);
    }
    let label = format!("{}  /  {}", l.change_name(), g.me().name());
    ui.button_label(Action::Rename, &label, x, y + 416., 396.);
    if !online {
        ui.button_label(Action::Restart, l.restart(), x, y + 469., 396.);
    }
    ui.button_label(Action::Lobby, l.leave(), x, y + if online { 469. } else { 522. }, 396.);
}

pub(super) fn guide(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    let touch = g.touch.active;
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.78);
    let (x, y) = ((ui.w - 980.) / 2., (ui.h - 648.) / 2.);
    ui.plate(x - 36., y - 20., 1052., 692., NAVY);
    ui.plate(x - 36., y - 20., 1052., 4., GOLD);
    ui.title(l.guide(), x, y, 790., 54., WHITE);
    ui.button_label(Action::Back, if touch { l.back() } else { l.back_key() }, x + 820., y + 9., 160.);
    ui.bold(l.movement(), x, y + 85., 395., 23., GOLD);
    let movement = if touch {
        [
            (l.left(), l.drag_move()),
            (l.right(), l.drag_aim()),
            (l.jump(), l.swim()),
            (l.sprint(), l.push()),
            (l.crouch(), l.hold_edge()),
            (l.belt(), l.select_slot()),
            (l.craft(), l.make_gear()),
            (l.clock(), l.tap_teams()),
            (l.pause(), l.aim_menu()),
        ]
    } else {
        [
            ("W A S D", l.move_keys()),
            (l.mouse(), l.look()),
            (l.space(), l.swim()),
            ("Q  /  CTRL", l.sprint_key()),
            ("SHIFT", l.sneak_key()),
            ("1 – 9", l.tool_key()),
            ("E", l.craft_key()),
            ("TAB", l.teams_key()),
            ("ESC", l.mouse_menu()),
        ]
    };
    for (i, (key, label)) in movement.into_iter().enumerate() {
        let dy = y + 127. + 38. * i as f32;
        ui.key(key, x, dy, 89.);
        ui.text(label, x + 106., dy + 1., 300., 18., WHITE);
    }
    let right = x + 414.;
    ui.bold(l.kit(), right, y + 85., 550., 23., GOLD);
    let tools = if touch {
        [
            (Icon::Blade, l.touch_sword()),
            (Icon::Axe, l.touch_axe()),
            (Icon::Bow, l.touch_bow()),
            (Icon::Brick, l.touch_brick()),
            (Icon::Bucket, l.touch_water()),
            (Icon::Bomb, l.touch_tnt()),
            (Icon::Ladder, l.touch_ladder()),
            (Icon::Stair, l.touch_stairs()),
            (Icon::Button, l.touch_button()),
            (Icon::Gun, l.touch_gun()),
        ]
    } else {
        [
            (Icon::Blade, l.key_sword()),
            (Icon::Axe, l.key_axe()),
            (Icon::Bow, l.key_bow()),
            (Icon::Brick, l.key_brick()),
            (Icon::Bucket, l.key_water()),
            (Icon::Bomb, l.key_tnt()),
            (Icon::Ladder, l.key_ladder()),
            (Icon::Stair, l.key_stairs()),
            (Icon::Button, l.key_button()),
            (Icon::Gun, l.key_gun()),
        ]
    };
    for i in 0..tools.len() {
        let (icon, label) = tools[g.belt.get(i).map_or(i, |item| *item as usize)];
        let dy = y + 121. + 34. * i as f32;
        ui.icon(icon, right, dy, 30.);
        if icon != Icon::Gun {
            ui.bold((i + 1).to_string(), right + 39., dy + 3., 20., 19., TIDE);
        }
        ui.text(label, right + 62., dy + 5., 504., 17., WHITE);
    }
    ui.fill(x, y + 475., 980., 1., SOFT, 0.42);
    ui.bold(l.core_heading(), x, y + 494., 480., 22., TIDE);
    ui.text(l.seals(), x, y + 531., 480., 18., WHITE);
    ui.text(l.vents(), x, y + 556., 480., 18., WHITE);
    ui.bold(l.flag_heading(), x + 510., y + 494., 470., 22., FLARE);
    ui.text(l.flag_score(), x + 510., y + 531., 470., 18., WHITE);
    ui.text(l.flag_return(), x + 510., y + 556., 470., 18., WHITE);
    ui.text(l.guide_tip(), x, y + 609., 980., 17., GOLD);
}

pub(super) fn teams(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    use rift_arena::{HZ, Team, TeamChoice};
    let state = &g.game.state;
    let Some(seat) = g.connection.and_then(|id| state.seats[id]) else { return };
    let (x, y) = ((ui.w - 680.) / 2., (ui.h - 538.) / 2.);
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.64);
    ui.fill(x - 32., y - 24., 744., 586., NAVY, 0.97);
    let status = if state.countdown > 0 {
        l.messages.starts(state.countdown.div_ceil(HZ)).to_string()
    } else if state.ended.is_some() {
        l.round_over().into()
    } else {
        l.in_progress().into()
    };
    ui.center(
        format!("{}    /    {} {}    /    {}", g.room, l.bots(), l.skill(state.skill), status),
        x,
        y,
        680.,
        24.,
        GOLD,
    );
    ui.label(l.choose_team(), x, y + 34., 680., 61., Face::Display, WHITE, Justify::Center);
    ui.plate(x, y + 118., 680., 5., PANEL);
    if state.countdown > 0 {
        ui.plate(x, y + 118., 680. * state.countdown as f32 / (10 * HZ) as f32, 5., GOLD);
    }
    for (i, (team, choice, color)) in
        [(Team::Tide, TeamChoice::Tide, TIDE), (Team::Flare, TeamChoice::Flare, FLARE)]
            .into_iter()
            .enumerate()
    {
        let left = x + i as f32 * 348.;
        let top = y + 149.;
        let n = state.players.iter().filter(|p| p.human() && p.team() == team).count();
        let selected = seat.player.map(Team::of) == Some(team);
        let capacity = state.arena.slots() / 2;
        let full = n == capacity;
        let hover = !full && ui.button(Action::Choose(choice), left, top, 332., 152.);
        ui.plate(left, top, 332., 152., if selected || hover { color } else { PANEL });
        ui.plate(left + 3., top + 6., 326., 143., PANEL);
        ui.fill(left + 3., top + 6., 326., 143., color, if selected { 0.25 } else { 0.05 });
        ui.key(if i == 0 { "1" } else { "2" }, left + 14., top + 14., 28.);
        ui.label(
            team.name().to_uppercase(),
            left,
            top + 22.,
            332.,
            56.,
            Face::Display,
            color,
            Justify::Center,
        );
        let label = if selected {
            l.your_team()
        } else if full {
            l.full()
        } else {
            l.players()
        };
        ui.center(format!("{n} / {capacity}    {label}"), left, top + 96., 332., 23., WHITE);
    }
    let hover = ui.button(Action::Choose(TeamChoice::Random), x, y + 317., 680., 74.);
    ui.plate(x, y + 317., 680., 74., if hover { GOLD } else { PANEL });
    ui.key("3", x + 14., y + 340., 28.);
    ui.center(l.random(), x, y + 333., 680., 32., if hover { NAVY } else { WHITE });
    ui.center(
        if seat.player.is_some() {
            l.ready()
        } else if seat.required {
            l.choose()
        } else {
            l.auto_team()
        },
        x,
        y + 411.,
        680.,
        23.,
        WHITE,
    );
    ui.button_label(Action::Lobby, l.leave_room(), x + 232., y + 476., 216.);
}

pub(super) fn name_editor(ui: &mut Screen, g: &Session, dialog: crate::session::NameDialog) {
    use crate::session::NameDialog;
    let l = &g.lang;
    ui.spots.clear();
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.86);
    let touch = g.touch.active && !cfg!(target_arch = "wasm32");
    let x = if touch { 48. } else { (ui.w - 470.) / 2. };
    let y = (ui.h - 245.) / 2.;
    ui.plate(x - 24., y - 22., 518., 288., NAVY);
    ui.plate(x - 24., y - 22., 518., 4., GOLD);
    ui.bold(
        if dialog == NameDialog::Default { l.default_name() } else { l.match_name() },
        x,
        y,
        470.,
        30.,
        WHITE,
    );
    ui.text(l.name_rules(), x, y + 45., 470., 18., SOFT);
    if g.pending_name.is_some() {
        ui.center("…", x, y + 94., 470., 28., TIDE);
        return;
    }
    let active = g.editing == Some(Field::Name);
    ui.button(Action::Edit(Field::Name), x, y + 83., 350., 44.);
    if !cfg!(target_arch = "wasm32") {
        ui.plate(x, y + 83., 350., 44., PANEL);
        let mut value = g.name_text.clone();
        if active && !g.selected {
            value.insert(g.caret.min(value.len()), '|');
        }
        ui.text(value, x + 12., y + 91., 326., 22., if active && g.selected { GOLD } else { WHITE });
        ui.button_label(Action::Paste(Field::Name), l.paste(), x + 360., y + 83., 110.);
    }
    ui.text(&g.notice, x, y + 145., 470., 18., GOLD);
    ui.button_label(Action::Back, l.cancel(), x, y + 193., 222.);
    ui.button_label(Action::ApplyName, l.done(), x + 240., y + 193., 230.);
}
