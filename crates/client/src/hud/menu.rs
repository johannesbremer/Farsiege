use super::*;
use crate::{
    practice::Drill,
    session::{Field, Kind},
};
use rift_arena::{BotSkill, Mode};

pub(super) fn lobby(ui: &mut Screen, g: &Session) {
    ui.image(Icon::Shade, 0., 0., (ui.w * 0.68).max(810.), ui.h, Color::WHITE);
    ui.image(Icon::Fade, 0., ui.h - 165., ui.w, 165., Color::WHITE);
    let x = (ui.w * 0.058).max(62.);
    let y = (ui.h - 760.) * 0.46;
    let width = 460.;
    ui.icon(Icon::Logo, x - 4., y + 67., 82.);
    ui.title("RIFTWARD", x + 86., y + 45., 101., 0x142334);
    ui.title("RIFTWARD", x + 86., y + 40., 101., WHITE);

    ui.bold("GAME MODE", x, y + 197., 18., GOLD);
    ui.fill(x + 100., y + 208., 360., 1., 0xb1c3d4, 0.32);
    for (i, (mode, icon, name)) in
        [(Mode::Core, Icon::Core, "Core Breach"), (Mode::Flag, Icon::Flag, "Capture the Flag")]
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
        ui.bold(name, bx + 68., by + 24., if i == 0 { 25. } else { 23. }, if active { GOLD } else { WHITE });
    }
    let rules = match g.mode {
        Mode::Core => {
            ["Break the enemy seals to drain their core.", "Patch your own vents with bricks to stop a leak."]
        }
        Mode::Flag => [
            "Steal their flag and run it back to your base.",
            "Keep your flag home to score. First to three wins.",
        ],
    };
    ui.text(rules[0], x, y + 330., 19., WHITE);
    ui.text(rules[1], x, y + 355., 19., 0xc3d3e2);
    let tab_y = y + 415.;
    ui.fill(x, tab_y + 42., width, 2., 0x63809c, 0.5);
    for (k, name, dx, w) in [
        (Kind::Bots, "OFFLINE", 0., 132.),
        (Kind::Online, "MULTIPLAYER", 132., 190.),
        (Kind::Practice, "PRACTICE", 322., 138.),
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
            [(Field::Room, "ROOM", &g.room), (Field::Server, "SERVER", &g.server)].into_iter().enumerate()
        {
            let fy = y + 466. + i as f32 * 34.;
            let active = g.editing == Some(field);
            let on = ui.button(Action::Edit(field), x + 70., fy, 390., 31.);
            ui.bold(label, x, fy + 4., 17., if active { GOLD } else { SOFT });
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
                ui.text(text, x + 78., fy + 5., 15., if active && g.selected { GOLD } else { WHITE });
                let over = ui.button(Action::Paste(field), x + 465., fy, 68., 31.);
                ui.plate(x + 465., fy, 68., 31., if over { 0x32516c } else { PANEL });
                ui.center("PASTE", x + 465., fy + 5., 68., 15., TIDE);
            }
            if field == Field::Server {
                let dx = x + 538.;
                let over = ui.button(Action::DefaultServer, dx, fy, 86., 31.);
                ui.plate(dx, fy, 86., 31., if over { 0x32516c } else { PANEL });
                ui.center("DEFAULT", dx, fy + 5., 86., 15., GOLD);
            }
            ui.plate(x + 70., fy + 29., 390., 2., if active { GOLD } else { SOFT });
        }
    } else if g.kind == Kind::Practice {
        for (i, d) in Drill::ALL.into_iter().enumerate() {
            let sx = x + 93. * (i % 5) as f32;
            let sy = y + 468. + 41. * (i / 5) as f32;
            let on = ui.button(Action::Drill(d), sx, sy, 88., 36.);
            ui.fill(sx, sy, 88., 36., if on { 0x335675 } else { PANEL }, 0.98);
            ui.center(d.name(g.mode), sx, sy + 7., 88., 17., if g.drill == d { GOLD } else { WHITE });
            if g.drill == d {
                ui.plate(sx, sy + 34., 88., 2., GOLD);
            }
        }
    } else {
        let n = g.arena.slots() / 2;
        ui.text(
            if g.skill == BotSkill::Off {
                "Solo   /   No bots".to_owned()
            } else {
                format!("{n}v{n}   /   You and {} bots   /   Offline", 2 * n - 1)
            },
            x,
            y + 485.,
            18.,
            0xd3e0ee,
        );
    }
    if !g.notice.is_empty() {
        let mut notice: String = g.notice.chars().take(65).collect();
        if g.notice.chars().count() > 65 {
            notice.push_str("...");
        }
        ui.text(notice, x, y + 532., 15., 0xffb49a);
    }
    let by = y + 566.;
    let on = ui.button(Action::Start, x, by, width, 70.);
    ui.plate(x, by + 5., width, 68., 0xab601c);
    ui.plate(x, by, width, 68., if on { 0xffdd82 } else { GOLD });
    ui.plate(x, by, width, 3., 0xffe6a0);
    ui.icon(Icon::Play, x + 21., by + 20., 28.);
    ui.title(
        match g.kind {
            Kind::Bots => "PLAY OFFLINE",
            Kind::Online => "JOIN ROOM",
            Kind::Practice => "START PRACTICE",
        },
        x + 63.,
        by + 9.,
        39.,
        NAVY,
    );
    ui.fill(x + width - 85., by + 19., 65., 30., 0x562b16, 0.19);
    ui.center(if g.touch.active { "TAP" } else { "ENTER" }, x + width - 85., by + 22., 65., 18., NAVY);
    let foot_y = ui.h - 64.;
    ui.key(if g.touch.active { "?" } else { "F1" }, x, foot_y, 33.);
    let guide = ui.button(Action::Guide, x, foot_y - 8., 130., 42.);
    ui.bold("HOW TO PLAY", x + 43., foot_y + 1., 18., if guide { GOLD } else { WHITE });
    let sound = ui.button(Action::Sound, x + 166., foot_y - 8., 123., 42.);
    ui.icon(if g.muted { Icon::Mute } else { Icon::Sound }, x + 166., foot_y + 1., 23.);
    ui.bold(
        if !g.audio_available {
            "NO AUDIO"
        } else if g.muted {
            "SOUND OFF"
        } else {
            "SOUND ON"
        },
        x + 198.,
        foot_y + 1.,
        18.,
        if sound { GOLD } else { WHITE },
    );
    if !cfg!(any(target_arch = "wasm32", target_os = "ios", target_os = "android")) {
        let quit = ui.button(Action::Quit, x + 320., foot_y - 8., 72., 42.);
        ui.bold("QUIT", x + 322., foot_y + 1., 18., if quit { GOLD } else { SOFT });
    }
    let on = ui.button(Action::TouchMode(!g.touch.active), x + 411., foot_y - 12., 166., 50.);
    ui.fill(x + 411., foot_y - 12., 166., 50., if g.touch.active { 0x175466 } else { PANEL }, 0.95);
    ui.center(
        if g.touch.active { "TOUCH ON" } else { "TOUCH OFF" },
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
        ui.bold("BOTS", left + 14., y + 23., 20., GOLD);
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
            ui.center(skill.label().to_uppercase(), x, y + 24., 104., 20., if active { NAVY } else { WHITE });
        }
        if g.kind == Kind::Online {
            ui.fill(left, y - 32., 540., 32., NAVY, 0.95);
            ui.text("The first player sets the bots for this room.", left + 14., y - 28., 17., SOFT);
        }
    }
    ui.fill(left, top, 540., 162., NAVY, 0.93);
    ui.image(Icon::Marker, left + 12., top + 8., 23., 23., color(GOLD));
    ui.bold("MAP", left + 42., top + 9., 18., GOLD);
    let subtitle = match g.arena {
        rift_arena::Arena::Sunvault => "Broken spans and high flanks".into(),
        rift_arena::Arena::Breakwater => "Open gaps and cannon piers".into(),
        arena => format!("{} blocks across the void", 2 * arena.front() - 1),
    };
    ui.text(subtitle, left + 98., top + 9., 17., WHITE);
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
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.8);
    let (x, y) = ((ui.w - 480.) / 2., ui.h / 2.);
    ui.icon(Icon::Logo, x + 196., y - 158., 88.);
    ui.center("CONNECTING", x, y - 58., 480., 48., GOLD);
    ui.center(format!("{}    /    {}", g.arena.label(), g.mode.label()), x, y + 4., 480., 22., WHITE);
    ui.center(format!("Room  {}", g.room), x, y + 36., 480., 19., SOFT);
    ui.button_label(Action::Back, "CANCEL", x + 135., y + 81., 210.);
}

pub(super) fn pause(ui: &mut Screen, g: &Session) {
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.78);
    let x = (ui.w - 396.) / 2.;
    let y = (ui.h - 508.) / 2.;
    ui.plate(x - 30., y - 20., 456., 549., NAVY);
    ui.plate(x - 30., y - 20., 456., 4., GOLD);
    let online = g.kind == Kind::Online;
    ui.title(if online { "MATCH MENU" } else { "PAUSED" }, x, y + 3., 57., WHITE);
    ui.text(
        if online {
            "The match continues while this menu is open.".into()
        } else {
            format!("Offline   /   {}", g.arena.label())
        },
        x,
        y + 76.,
        18.,
        SOFT,
    );
    ui.button_label(Action::Back, "RESUME", x, y + 121., 396.);
    ui.button_label(Action::Guide, "HOW TO PLAY", x, y + 174., 396.);
    ui.bold(if g.touch.active { "AIM SENSITIVITY" } else { "MOUSE SENSITIVITY" }, x, y + 250., 21., WHITE);
    ui.button_label(Action::Sensitivity(-1), "-", x + 222., y + 241., 53.);
    ui.center(g.sensitivity.to_string(), x + 276., y + 249., 65., 22., GOLD);
    ui.button_label(Action::Sensitivity(1), "+", x + 343., y + 241., 53.);
    if g.audio_available {
        ui.button_label(Action::Sound, if g.muted { "SOUND OFF" } else { "SOUND ON" }, x, y + 305., 396.);
    } else {
        ui.center("AUDIO OFF    /    FLATPAK", x, y + 314., 396., 20., SOFT);
    }
    if !online {
        ui.button_label(Action::Restart, "RESTART MATCH", x, y + 388., 396.);
    }
    ui.button_label(Action::Lobby, "LEAVE MATCH", x, y + 441., 396.);
}

pub(super) fn guide(ui: &mut Screen, touch: bool) {
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.78);
    let (x, y) = ((ui.w - 980.) / 2., (ui.h - 648.) / 2.);
    ui.plate(x - 36., y - 20., 1052., 692., NAVY);
    ui.plate(x - 36., y - 20., 1052., 4., GOLD);
    ui.title("HOW TO PLAY", x, y, 54., WHITE);
    ui.button_label(Action::Back, if touch { "BACK" } else { "BACK   /   ESC" }, x + 820., y + 9., 160.);
    ui.bold("MOVEMENT", x, y + 85., 23., GOLD);
    let movement = if touch {
        [
            ("LEFT", "Drag to move"),
            ("RIGHT", "Drag to aim, even while firing"),
            ("JUMP", "Jump or swim up"),
            ("SPRINT", "Push farther forward to run"),
            ("CROUCH", "Tap to hold the edge"),
            ("BELT", "Tap a slot to select a tool"),
            ("CRAFT", "Turn iron and bricks into gear"),
            ("CLOCK", "Teams and bot orders"),
            ("PAUSE", "Menu and aim sensitivity"),
        ]
    } else {
        [
            ("W A S D", "Move"),
            ("MOUSE", "Look around"),
            ("SPACE", "Jump or swim up"),
            ("Q  /  CTRL", "Sprint"),
            ("SHIFT", "Crouch and hold the edge"),
            ("1 – 9", "Choose a tool or scroll"),
            ("E", "Craft from iron and bricks"),
            ("TAB", "Teams and bot orders (1–4)"),
            ("ESC", "Menu and mouse sensitivity"),
        ]
    };
    for (i, (key, label)) in movement.into_iter().enumerate() {
        let dy = y + 127. + 38. * i as f32;
        ui.key(key, x, dy, 89.);
        ui.text(label, x + 106., dy + 1., 18., WHITE);
    }
    let right = x + 414.;
    ui.bold("YOUR KIT", right, y + 85., 23., GOLD);
    let tools = if touch {
        [
            (Icon::Blade, "Tap Attack to strike. Hold Guard to raise your shield."),
            (Icon::Axe, "Hold Mine to break blocks. Strike a shield to disable it."),
            (Icon::Bow, "Hold Draw, aim and release to shoot."),
            (Icon::Brick, "Hold Build as you walk forward to bridge gaps."),
            (Icon::Bucket, "Aim down and tap Water just before landing to stop a fall."),
            (Icon::Bomb, "TNT lights on placement. Wet TNT launches dry TNT."),
            (Icon::Ladder, "Build on a wall. Move forward to climb and crouch to hang."),
            (Icon::Stair, "Crouch and aim down. Build while moving forward."),
            (Icon::Button, "Dig by the objective. Build on bedrock to deny placement."),
            (Icon::Gun, "At a midfield cannon, select TNT and tap Fire."),
        ]
    } else {
        [
            (Icon::Blade, "Left click to strike. Right click to raise your shield."),
            (Icon::Axe, "Hold left to mine iron or blocks. Chop to break a guard."),
            (Icon::Bow, "Hold left to draw. Release to shoot."),
            (Icon::Brick, "Hold W and right click to bridge forward."),
            (Icon::Bucket, "Right click the floor just before landing to stop a fall."),
            (Icon::Bomb, "Right click to place TNT and start the fuse."),
            (Icon::Ladder, "Hold right on a wall to extend. Climb with W, hang with Shift."),
            (Icon::Stair, "Crouch, aim down and hold W + right click to build uphill."),
            (Icon::Button, "Dig by the objective. Right click bedrock to block building."),
            (Icon::Gun, "At a midfield cannon, select TNT and left click to fire."),
        ]
    };
    for (i, (icon, label)) in tools.into_iter().enumerate() {
        let dy = y + 121. + 34. * i as f32;
        ui.icon(icon, right, dy, 30.);
        if icon != Icon::Gun {
            ui.bold((i + 1).to_string(), right + 39., dy + 3., 19., TIDE);
        }
        ui.text(label, right + 62., dy + 5., 17., WHITE);
    }
    ui.fill(x, y + 475., 980., 1., SOFT, 0.42);
    ui.bold("CORE BREACH", x, y + 494., 22., TIDE);
    ui.text("Mine the diamond seals or hit them with TNT.", x, y + 531., 18., WHITE);
    ui.text("Patch with bricks. Water shields seals from blasts.", x, y + 556., 18., WHITE);
    ui.bold("CAPTURE THE FLAG", x + 510., y + 494., 22., FLARE);
    ui.text("Touch their flag and bring it to your own flag.", x + 510., y + 531., 18., WHITE);
    ui.text("Touch a dropped friendly flag to return it.", x + 510., y + 556., 18., WHITE);
    ui.text("Rush now or mine iron near spawn. Two blocks buy armor. One buys a blade or axe. You lose your gear on death.",x,y+609.,17.,GOLD);
}

pub(super) fn teams(ui: &mut Screen, g: &Session) {
    use rift_arena::{HZ, Team, TeamChoice};
    let state = &g.game.state;
    let Some(seat) = g.connection.and_then(|id| state.seats[id]) else { return };
    let (x, y) = ((ui.w - 680.) / 2., (ui.h - 538.) / 2.);
    ui.fill(0., 0., ui.w, ui.h, NAVY, 0.64);
    ui.fill(x - 32., y - 24., 744., 586., NAVY, 0.97);
    let status = if state.countdown > 0 {
        format!("STARTS IN {}s", state.countdown.div_ceil(HZ))
    } else if state.ended.is_some() {
        "ROUND OVER".into()
    } else {
        "MATCH IN PROGRESS".into()
    };
    ui.center(
        format!("{}    /    BOTS {}    /    {}", g.room, state.skill.label().to_uppercase(), status),
        x,
        y,
        680.,
        24.,
        GOLD,
    );
    ui.label("CHOOSE YOUR TEAM", x, y + 34., 680., 61., Face::Display, WHITE, Justify::Center);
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
            "YOUR TEAM"
        } else if full {
            "FULL"
        } else {
            "PLAYERS"
        };
        ui.center(format!("{n} / {capacity}    {label}"), left, top + 96., 332., 23., WHITE);
    }
    let hover = ui.button(Action::Choose(TeamChoice::Random), x, y + 317., 680., 74.);
    ui.plate(x, y + 317., 680., 74., if hover { GOLD } else { PANEL });
    ui.key("3", x + 14., y + 340., 28.);
    ui.center("RANDOM", x, y + 333., 680., 32., if hover { NAVY } else { WHITE });
    ui.center(
        if seat.player.is_some() {
            "Ready! You can switch teams until the match starts."
        } else if seat.required {
            "Choose a team or Random to join."
        } else {
            "No pick? You’ll join a random team at zero."
        },
        x,
        y + 411.,
        680.,
        23.,
        WHITE,
    );
    ui.button_label(Action::Lobby, "LEAVE ROOM", x + 232., y + 476., 216.);
}
