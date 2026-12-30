use super::*;
use crate::session::{Field, Kind};
use rift_arena::BotSkill;

pub(super) fn game_version() -> &'static str {
    option_env!("RIFTWARD_UPDATE_VERSION")
        .or(option_env!("RELEASE_VERSION"))
        .unwrap_or(env!("CARGO_PKG_VERSION"))
}

fn info(ui: &mut Screen, g: &Session, left: f32) {
    let l = &g.lang;
    ui.shortcut(Action::Info, l.version(), "I", left, 28., 154.);
    ui.shortcut(Action::Language, l.name(), "L", left + 164., 28., 176.);
    let mut name_y = 82.;
    if g.show_info {
        ui.plate(left, 70., 154., 3., TIDE);
        name_y = 156.;
        ui.plate(left, 82., 340., 64., NAVY);
        ui.plate(left, 82., 340., 3., GOLD);
        if g.update_required {
            ui.center(g.lang.update_required(), left + 12., 102., 316., 18., GOLD);
        } else {
            ui.icon(Icon::Logo, left + 14., 96., 36.);
            ui.bold("FARSIEGE", left + 62., 102., 137., 21., WHITE);
            ui.center(format!("v{}", game_version()), left + 202., 102., 128., 21., TIDE);
            #[cfg(target_arch = "wasm32")]
            if let Some(installer) = g.desktop_download {
                use crate::desktop_download::DesktopDownload;
                let label = match installer {
                    DesktopDownload::Windows => l.download_windows(),
                    DesktopDownload::Mac => l.download_mac(),
                };
                ui.plate(left, 146., 340., 58., NAVY);
                ui.button_label(Action::Download(installer), label, left + 14., 146., 312.);
                name_y = 214.;
            }
        }
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if let Some(bottom) = update_controls(ui, g, left) {
        name_y = bottom + 10.;
    }
    let label = g.default_name.as_ref().map_or_else(|| l.default_name(), |name| name.as_str());
    ui.shortcut(Action::Rename, label, "N", left, name_y, 340.);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn update_controls(ui: &mut Screen, g: &Session, left: f32) -> Option<f32> {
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
        _ => return None,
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
        (left - 296., 28., 286.)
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
    g.show_info.then_some(y + 58.)
}

fn touch_toggle(ui: &mut Screen, g: &Session, x: f32, y: f32, width: f32) {
    let label = if g.touch.active { g.lang.touch_on() } else { g.lang.touch_off() };
    ui.shortcut(Action::TouchMode(!g.touch.active), label, "T", x, y, width);
}

#[allow(clippy::too_many_arguments)]
fn lobby_option(
    ui: &mut Screen,
    action: Action,
    label: &str,
    x: f32,
    y: f32,
    w: f32,
    selected: bool,
    population: (usize, bool),
) {
    let hover = ui.button(action, x, y, w, 54.);
    ui.plate(
        x,
        y,
        w,
        54.,
        if hover {
            0x335675
        } else if selected {
            0x273b50
        } else {
            PANEL
        },
    );
    if selected {
        ui.plate(x, y + 51., w, 3., GOLD);
    }
    let (count, exact) = population;
    let ink = if selected { GOLD } else { WHITE };
    if count == 0 {
        ui.center(label, x + 5., y + 14., w - 10., 20., ink);
        return;
    }
    let accent = if exact { TIDE } else { SOFT };
    let digits = count.ilog10() as f32 + 1.;
    let right = x + w - 8. - 10. * digits;
    ui.center(label, x + 4., y + 14., right - x - 20., 20., ink);
    ui.plate(right - 12., y + 20., 6., 6., accent);
    ui.plate(right - 14., y + 27., 10., 6., accent);
    ui.bold(count.to_string(), right, y + 14., 10. * digits + 4., 20., accent);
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
    let y = ui.h * 0.5 - 280.;
    let width = 460.;
    info(ui, g, ui.w - 369.);
    ui.icon(Icon::Logo, x - 4., y + 67., 82.);
    ui.title("FARSIEGE", x + 86., y + 45., 500., 101., 0x142334);
    ui.title("FARSIEGE", x + 86., y + 40., 500., 101., WHITE);

    ui.icon(Icon::Flag, x, y + 165., 30.);
    ui.bold(l.mode_flag(), x + 40., y + 166., width - 40., 22., TIDE);
    let tab_y = y + 224.;
    ui.fill(x, tab_y + 42., width, 2., 0x63809c, 0.5);
    for (i, (k, name)) in
        [(Kind::Bots, l.singleplayer_tab()), (Kind::Online, l.multiplayer())].into_iter().enumerate()
    {
        let w = width / 2.;
        let dx = i as f32 * w;
        let on = ui.button(Action::Kind(k), x + dx, tab_y - 2., w, 47.);
        let active = k == g.kind;
        let tab = !ui.touch && !active && !(cfg!(target_arch = "wasm32") && g.kind == Kind::Online);
        if tab {
            ui.key("TAB", x + dx + 10., tab_y + 8., 41.);
        }
        let inset = if tab { 49. } else { 0. };
        if active {
            ui.fill(x + dx, tab_y - 2., w, 46., 0x35d5eb, 0.11);
            ui.plate(x + dx, tab_y + 41., w, 3., TIDE);
        }
        ui.center(
            name,
            x + dx + inset,
            tab_y + 6.,
            w - inset,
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
        for (i, (field, label, value, reset)) in [
            (Field::Room, l.room(), &g.room, Action::DefaultRoom),
            (Field::Server, l.server(), &g.server, Action::DefaultServer),
        ]
        .into_iter()
        .enumerate()
        {
            let fy = tab_y + 64. + i as f32 * 40.;
            let active = g.editing == Some(field);
            let on = ui.button(Action::Edit(field), x + 70., fy, 463., 31.);
            ui.bold(label, x, fy + 4., 66., 17., if active { GOLD } else { SOFT });
            ui.plate(x + 70., fy, 463., 31., if on || active { 0x32516c } else { PANEL });
            if !cfg!(target_arch = "wasm32") {
                let caret = g.caret.min(value.len());
                let start = if active && !g.selected { caret.saturating_sub(45) } else { 0 };
                let mut text: String = value.chars().skip(start).take(50).collect();
                if active && !g.selected && g.startup.fract() < 0.5 {
                    text.insert(caret - start, '|');
                }
                if start > 0 {
                    text.insert(0, '…');
                }
                if value.len() > start + 50 {
                    text.push('…');
                }
                ui.text(text, x + 78., fy + 5., 448., 15., if active && g.selected { GOLD } else { WHITE });
            }
            let dx = x + 538.;
            let over = ui.button(reset, dx, fy, 86., 31.);
            ui.plate(dx, fy, 86., 31., if over { 0x32516c } else { PANEL });
            ui.center(l.restore_default(), dx, fy + 5., 86., 15., GOLD);
            ui.plate(x + 70., fy + 29., 463., 2., if active { GOLD } else { SOFT });
        }
    }
    let by = tab_y + if g.kind == Kind::Online { 160. } else { 72. };
    if !g.notice.is_empty() && !(g.update_required && g.show_info) {
        ui.label(
            &g.notice,
            x,
            by + if ui.touch { 80. } else { 89. },
            620.,
            17.,
            Face::Body,
            0xffb49a,
            Justify::Left,
        );
    }
    let on = ui.button(Action::Start, x, by, width, 70.);
    ui.plate(x, by + 5., width, 68., 0xab601c);
    ui.plate(x, by, width, 68., if on { 0xffdd82 } else { GOLD });
    ui.plate(x, by, width, 3., 0xffe6a0);
    ui.icon(Icon::Play, x + 21., by + 20., 28.);
    ui.title(
        match g.kind {
            Kind::Bots => l.play_singleplayer(),
            Kind::Online => l.join_room(),
        },
        x + 63.,
        by + 9.,
        if ui.touch { width - 78. } else { 304. },
        39.,
        NAVY,
    );
    ui.key(l.enter(), x + width - 85., by + 21., 65.);
    let foot_y = ui.h - 74.;
    let sound = if !g.audio_available {
        l.no_audio()
    } else if g.muted {
        l.sound_off()
    } else {
        l.sound_on()
    };
    ui.shortcut(Action::Guide, l.guide(), "F1", x, foot_y, 166.);
    ui.shortcut(Action::Sound, sound, "M", x + 176., foot_y, 150.);
    touch_toggle(ui, g, x + 336., foot_y, 150.);
    let left = ui.w - 569.;
    let top = tab_y + 82.;
    {
        let y = top - 82.;
        ui.fill(left, y, 540., 74., NAVY, 0.95);
        ui.bold(l.bots(), left + 14., y + 23., if ui.touch { 78. } else { 44. }, 20., GOLD);
        ui.key("B", left + 62., y + 24., 27.);
        for (i, skill) in BotSkill::ALL.into_iter().enumerate() {
            let x = left + 99. + i as f32 * 109.;
            if g.kind == Kind::Online {
                lobby_option(
                    ui,
                    Action::Skill(skill),
                    l.skill(skill),
                    x,
                    y + 10.,
                    104.,
                    skill == g.skill,
                    g.lobby_counts.skill(skill, g.arena),
                );
            } else {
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
        }
    }
    ui.fill(left, top, 540., 162., NAVY, 0.93);
    ui.bold(l.map_title(), left + 14., top + 7., if ui.touch { 120. } else { 44. }, 20., GOLD);
    ui.key("V", left + 62., top + 6., 27.);
    if g.arena.flags_per_team() > 1 {
        let lanes = if g.arena.flags_per_team() == 3 { "A / B / C" } else { "A / B" };
        ui.center(format!("{}   {lanes}", l.flag()), left + 155., top + 8., 210., 18., TIDE);
    }
    if g.kind == Kind::Online {
        let n = g.arena.slots() / 2;
        ui.label(format!("{n}v{n}"), left + 240., top + 8., 286., 18., Face::Bold, SOFT, Justify::Right);
    }
    for (i, arena) in rift_arena::Arena::ALL.into_iter().enumerate() {
        let bx = left + 10. + (i % 4) as f32 * 131.;
        let by = top + 39. + (i / 4) as f32 * 59.;
        if g.kind == Kind::Online {
            let count = g.lobby_counts.rooms[i].map_or((0, false), |(skill, n)| (n, skill == g.skill));
            lobby_option(
                ui,
                Action::Arena(arena),
                &arena.label().to_uppercase(),
                bx,
                by,
                126.,
                arena == g.arena,
                count,
            );
            continue;
        }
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
        let color = if selected { NAVY } else { TIDE };
        ui.center(format!("{n}v{n}"), bx, by + 28., 126., 17., color);
    }
    inventory(ui, g, left, top + 170.);
}

fn inventory(ui: &mut Screen, g: &Session, x: f32, y: f32) {
    let drag = g.touch.drag.as_ref();
    let pointer = drag.map(|d| d.pos / ui.scale).or(ui.mouse);
    ui.fill(x, y, 540., 75., NAVY, 0.96);
    for (i, item) in g.belt.into_iter().enumerate() {
        let sx = x + 11. + i as f32 * 58.;
        let sy = y + 10.;
        ui.button(Action::BeltSlot(i), sx - 2., sy - 2., 58., 59.);
        let over = pointer.is_some_and(|p| Rect::new(sx - 2., sy - 2., sx + 56., sy + 57.).contains(p));
        let source = drag.is_some_and(|d| d.slot == i);
        let edge = if source {
            GOLD
        } else if over {
            TIDE
        } else {
            0x38516d
        };
        ui.plate(sx, sy, 54., 55., edge);
        ui.plate(sx + 2., sy + 2., 50., 51., if over && !source { 0x204761 } else { PANEL });
        ui.image(
            ICONS[item as usize],
            sx + 9.,
            sy + 10.,
            38.,
            38.,
            Color::WHITE.with_alpha(if source { 0.22 } else { 1. }),
        );
        if !ui.touch {
            ui.bold((i + 1).to_string(), sx + 5., sy + 1., 15., 15., if source { GOLD } else { WHITE });
        }
    }
    if let Some(d) = drag {
        let p = d.pos / ui.scale;
        let dx = (p.x - 30.).clamp(0., ui.w - 60.);
        let dy = (p.y - 78.).clamp(0., ui.h - 60.);
        ui.fill(dx + 4., dy + 5., 60., 60., NAVY, 0.65);
        ui.plate(dx, dy, 60., 60., GOLD);
        ui.plate(dx + 2., dy + 2., 56., 56., 0x32405a);
        ui.icon(ICONS[g.belt[d.slot] as usize], dx + 6., dy + 6., 48.);
    }
}

pub(super) fn connecting(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.8);
    let (x, y) = ((ui.w - 480.) / 2., ui.h / 2.);
    ui.icon(Icon::Logo, x + 196., y - 158., 88.);
    ui.center(l.connecting(), x, y - 58., 480., 48., GOLD);
    ui.center(g.arena.label(), x, y + 4., 480., 22., WHITE);
    ui.center(l.messages.room_name(&g.room).to_string(), x, y + 36., 480., 19., SOFT);
    ui.shortcut(Action::Back, l.cancel(), "ESC", x + 135., y + 81., 210.);
}

pub(super) fn pause(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.78);
    let x = (ui.w - 520.) / 2.;
    let y = (ui.h - 607.) / 2.;
    ui.plate(x - 30., y - 20., 580., 648., NAVY);
    ui.plate(x - 30., y - 20., 580., 4., GOLD);
    let online = g.kind == Kind::Online;
    ui.title(if online { l.match_menu() } else { l.paused() }, x, y + 3., 520., 57., WHITE);
    ui.text(
        if online {
            l.still_live().into()
        } else {
            format!("{}   /   {}", l.singleplayer(), g.arena.label())
        },
        x,
        y + 76.,
        520.,
        18.,
        SOFT,
    );
    ui.shortcut(Action::Back, l.resume(), "ESC", x, y + 108., 520.);
    if ui.touch {
        ui.shortcut(Action::Guide, l.guide(), "F1", x, y + 161., 255.);
        let label = if g.smart_action { l.smart_on() } else { l.smart_off() };
        ui.button_label(Action::ToggleSmartSelection, label, x + 265., y + 161., 255.);
    } else {
        ui.shortcut(Action::Guide, l.guide(), "F1", x, y + 161., 520.);
    }
    ui.bold(if g.touch.active { l.aim_speed() } else { l.mouse_speed() }, x, y + 218., 340., 21., WHITE);
    for (delta, key, sx) in [(-1, "-", x + 346.), (1, "+", x + 467.)] {
        let over = ui.button(Action::Sensitivity(delta), sx, y + 209., 53., 44.);
        ui.plate(sx, y + 209., 53., 44., if over { 0x335675 } else { PANEL });
        if ui.touch {
            ui.center(key, sx, y + 214., 53., 26., WHITE);
        } else {
            ui.key(key, sx + 13., y + 218., 27.);
        }
    }
    ui.center(g.sensitivity.to_string(), x + 400., y + 217., 65., 22., GOLD);
    if g.audio_available {
        ui.shortcut(
            Action::Sound,
            if g.muted { l.sound_off() } else { l.sound_on() },
            "M",
            x,
            y + 260.,
            255.,
        );
    } else {
        ui.center(l.flatpak(), x, y + 269., 255., 20., SOFT);
    }
    touch_toggle(ui, g, x + 265., y + 260., 255.);
    inventory(ui, g, x - 10., y + 323.);
    ui.shortcut(Action::Rename, g.me().name(), "N", x, y + 416., 354.);
    ui.shortcut(
        Action::Performance,
        if g.performance.is_some() { "FPS +" } else { "FPS" },
        "F3",
        x + 364.,
        y + 416.,
        156.,
    );
    if !online {
        ui.shortcut(Action::Restart, l.restart(), "R", x, y + 469., 520.);
    }
    ui.shortcut(Action::Lobby, l.leave(), "L", x, y + if online { 469. } else { 522. }, 520.);
}

pub(super) fn guide(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    let touch = g.touch.active;
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.78);
    let (x, y) = ((ui.w - 980.) / 2., (ui.h - 648.) / 2.);
    ui.plate(x - 36., y - 20., 1052., 692., NAVY);
    ui.plate(x - 36., y - 20., 1052., 4., GOLD);
    ui.title(l.guide(), x, y, 790., 54., WHITE);
    ui.shortcut(Action::Back, l.back(), "ESC", x + 820., y + 9., 160.);
    ui.bold(l.movement(), x, y + 85., 395., 23., GOLD);
    let movement = if touch {
        [
            (l.left(), l.drag_move()),
            (l.right(), l.drag_aim()),
            (l.jump(), l.swim()),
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
            ("SHIFT", l.sneak_key()),
            ("1 – 9", l.tool_key()),
            ("E", l.craft_key()),
            ("TAB", l.teams_key()),
            ("ESC", l.mouse_menu()),
        ]
    };
    for (i, (key, label)) in movement.into_iter().enumerate() {
        let dy = y + 127. + 38. * i as f32;
        if touch {
            ui.bold(key, x, dy + 1., 98., 18., TIDE);
        } else {
            ui.key(key, x, dy, 89.);
        }
        ui.text(label, x + 106., dy + 1., 300., 18., WHITE);
    }
    if !touch && !cfg!(any(target_arch = "wasm32", target_os = "ios", target_os = "android")) {
        ui.key("F12", x, y + 431., 89.);
        ui.text(l.screenshot(), x + 106., y + 432., 300., 18., WHITE);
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
        if !touch && icon != Icon::Gun {
            ui.bold((i + 1).to_string(), right + 39., dy + 3., 20., 19., TIDE);
        }
        let inset = if touch { 40. } else { 62. };
        ui.text(label, right + inset, dy + 5., 566. - inset, 17., WHITE);
    }
    ui.fill(x, y + 475., 980., 1., SOFT, 0.42);
    ui.bold(l.flag_heading(), x, y + 494., 980., 22., TIDE);
    ui.text(l.flag_score(), x, y + 531., 980., 18., WHITE);
    ui.text(l.flag_return(), x, y + 556., 980., 18., WHITE);
    ui.text(l.guide_tip(), x, y + 609., 980., 17., GOLD);
}

fn waiting_players(
    ui: &mut Screen,
    g: &Session,
    team: Option<rift_arena::Team>,
    x: f32,
    y: f32,
    hover: bool,
) {
    use rift_arena::Player;
    let slots = if team.is_some() { 2 } else { 4 };
    let width = if team.is_some() { 312. } else { 576. };
    let names = g.waiting_players(team);
    let count = names.clone().count();
    let page = g.roster_page.min(count.saturating_sub(1) / Session::WAITING_NAMES);
    let shown = (count - page * Session::WAITING_NAMES).min(Session::WAITING_NAMES);
    let rows = shown.div_ceil(slots);
    for (i, (id, seat)) in names.skip(page * Session::WAITING_NAMES).take(shown).enumerate() {
        let name = seat
            .name
            .as_ref()
            .map_or_else(|| Player::slot_name(seat.player.unwrap_or(id), false), |n| n.as_str());
        let row = i / slots;
        let columns = (shown - row * slots).min(slots);
        let cell = width / columns as f32;
        let left = x - width / 2. + (i % slots) as f32 * cell;
        let top = y + (row as f32 - (rows - 1) as f32 / 2.) * 22.;
        let color = if hover {
            NAVY
        } else if g.connection == Some(id) {
            GOLD
        } else {
            WHITE
        };
        ui.center(name, left + 3., top, cell - 6., 20., color);
    }
}

pub(super) fn teams(ui: &mut Screen, g: &Session) {
    let l = &g.lang;
    use rift_arena::{HZ, Team, TeamChoice};
    let state = &g.game.state;
    let Some(seat) = g.connection.and_then(|id| state.seats[id]) else { return };
    let roster = state.countdown > 0;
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
        let selected = seat.player.map(Team::of) == Some(team) && !(roster && seat.random);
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
            top + if roster { 10. } else { 22. },
            332.,
            if roster { 48. } else { 56. },
            Face::Display,
            color,
            Justify::Center,
        );
        if roster {
            waiting_players(ui, g, Some(team), left + 166., top + 94., false);
            if full {
                ui.label(l.full(), left + 246., top + 16., 74., 16., Face::Bold, SOFT, Justify::Right);
            }
            continue;
        }
        let label = if selected {
            l.your_team()
        } else if full {
            l.full()
        } else {
            l.players()
        };
        ui.center(format!("{n} / {capacity}    {label}"), left, top + 96., 332., 23., WHITE);
    }
    let height = if roster { 94. } else { 74. };
    let hover = ui.button(Action::Choose(TeamChoice::Random), x, y + 317., 680., height);
    ui.plate(x, y + 317., 680., height, if hover { GOLD } else { PANEL });
    ui.key("3", x + 14., y + 317. + height / 2. - 12., 28.);
    let random_names = roster && g.waiting_players(None).next().is_some();
    ui.center(
        l.random(),
        x,
        y + if random_names { 321. } else { 317. + height / 2. - 21. },
        680.,
        32.,
        if hover { NAVY } else { WHITE },
    );
    if random_names {
        waiting_players(ui, g, None, x + 340., y + 370., hover);
    }
    if roster && g.roster_pages() > 1 {
        let label = l.messages.page(g.roster_page + 1, g.roster_pages()).to_string();
        ui.button_label(Action::RosterPage, &label, x + 464., y + 476., 216.);
    }
    if seat.player.is_some() || seat.required {
        ui.center(
            if seat.player.is_some() { l.ready() } else { l.choose() },
            x,
            y + if roster { 426. } else { 411. },
            680.,
            23.,
            WHITE,
        );
    }
    ui.shortcut(Action::Lobby, l.leave_room(), "ESC", x + 232., y + 476., 216.);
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
        if dialog != NameDialog::Default {
            l.match_name()
        } else if g.name_text.is_empty() {
            l.default_name()
        } else {
            l.change_name()
        },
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
    ui.button(Action::Edit(Field::Name), x, y + 83., 470., 44.);
    if !cfg!(target_arch = "wasm32") {
        ui.plate(x, y + 83., 470., 44., PANEL);
        let mut value = g.name_text.clone();
        if active && !g.selected {
            value.insert(g.caret.min(value.len()), '|');
        }
        ui.text(value, x + 12., y + 91., 446., 22., if active && g.selected { GOLD } else { WHITE });
    }
    ui.text(&g.notice, x, y + 145., 470., 18., GOLD);
    ui.shortcut(Action::Back, l.cancel(), "ESC", x, y + 193., 222.);
    ui.shortcut(Action::ApplyName, l.done(), l.enter(), x + 240., y + 193., 230.);
}
