//! Translate touches into the same short-lived inputs used by keyboard and mouse.
//! Each finger keeps the role it started with, even when it slides across a button.
use crate::{
    hud::Hotspots,
    session::{Action, Page, Session},
};
use bevy::{input::touch::TouchPhase, prelude::*, window::WindowEvent};
use rift_arena::{Game, Input, Item, key};
use std::collections::BTreeMap;

pub fn default_active() -> bool {
    #[cfg(target_arch = "wasm32")]
    return web_sys::window().is_some_and(|w| {
        let size = |n: Result<wasm_bindgen::JsValue, _>| n.ok().and_then(|v| v.as_f64()).unwrap_or(f64::MAX);
        size(w.inner_width()) <= 960. || size(w.inner_height()) <= 540.
    });
    #[cfg(not(target_arch = "wasm32"))]
    cfg!(any(target_os = "android", target_os = "ios"))
}

enum Finger {
    Stick { origin: Vec2, offset: Vec2 },
    Aim { previous: Vec2, key: u16 },
}

pub struct BeltDrag {
    pub slot: usize,
    pub pos: Vec2,
    finger: Option<u64>,
}

#[derive(Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    Preview,
    Manual,
    Locked,
    Swing,
    Cannon,
}

impl Selection {
    pub fn update(&mut self, game: &Game, id: usize, input: &mut Input, taps: &mut u16) {
        let pressed = (input.keys | *taps) & key::ACTION != 0;
        match self {
            Self::Preview => {
                let item = game.suggested_item(id, *input);
                // Only fire if FIRE was already visible when the press began.
                if pressed && item == Item::Tnt && input.item != Item::Tnt {
                    input.item = Item::Blade;
                } else {
                    input.item = item;
                }
                if pressed {
                    *self = match input.item {
                        Item::Blade => Self::Swing,
                        Item::Tnt => Self::Cannon,
                        _ => Self::Locked,
                    };
                }
            }
            Self::Manual if pressed => {
                *self = if input.item == Item::Tnt && game.state.nearby_cannon(id, &game.terrain).is_some() {
                    Self::Cannon
                } else {
                    Self::Locked
                };
            }
            Self::Swing if pressed && game.suggested_item(id, *input) == Item::Brick => {
                input.item = Item::Brick;
                *self = Self::Locked;
            }
            _ => (),
        }
        if *self == Self::Cannon {
            // A held press cannot spend more ammunition or turn into placing TNT.
            input.keys &= !key::ACTION;
            if game.state.nearby_cannon(id, &game.terrain).is_none() {
                *taps &= !key::ACTION;
            }
        }
    }

    pub fn release(&mut self) {
        if *self != Self::Manual {
            *self = Self::Preview;
        }
    }
}

#[derive(Default)]
pub struct TouchPad {
    pub selection: Selection,
    pub active: bool,
    pub pinned: bool,
    pub crouch: bool,
    pub roster: bool,
    pub action: Option<Action>,
    pub drag: Option<BeltDrag>,
    pub keys: u16,
    pub taps: u16,
    pub look: Vec2,
    fingers: BTreeMap<u64, Finger>,
}

impl TouchPad {
    pub fn reset(&mut self) {
        *self = Self { active: self.active, pinned: self.pinned, ..default() };
    }

    pub fn stick(&self) -> Option<(Vec2, Vec2)> {
        self.fingers.values().find_map(|finger| match finger {
            Finger::Stick { origin, offset } => Some((*origin, *offset)),
            _ => None,
        })
    }

    fn start(&mut self, id: u64, pos: Vec2, button: Option<Action>, play: bool, left: bool) {
        // Tapping Resume must not undo an explicit switch to mouse controls.
        // A gameplay touch can still recover controls on a touch-only device.
        if !self.active && (play || !self.pinned) {
            self.active = true;
            self.pinned = false;
        }
        let finger = match button {
            Some(Action::Hold(bit)) if play => {
                self.taps |= bit;
                Finger::Aim { previous: pos, key: bit }
            }
            Some(action) => {
                self.action = Some(action);
                return;
            }
            None if !play => return,
            None if left && self.stick().is_none() => Finger::Stick { origin: pos, offset: Vec2::ZERO },
            None => Finger::Aim { previous: pos, key: 0 },
        };
        self.fingers.insert(id, finger);
    }

    fn move_to(&mut self, id: u64, pos: Vec2) {
        match self.fingers.get_mut(&id) {
            Some(Finger::Stick { origin, offset }) => *offset = pos - *origin,
            Some(Finger::Aim { previous, .. }) => {
                self.look += (pos - *previous) * 2.4;
                *previous = pos;
            }
            None => (),
        }
    }

    fn held(&self) -> u16 {
        let mut keys = if self.crouch { key::SNEAK } else { 0 };
        for finger in self.fingers.values() {
            match finger {
                Finger::Aim { key, .. } => keys |= key,
                Finger::Stick { offset, .. } => {
                    let d = offset.clamp_length_max(86.);
                    for (amount, bit) in
                        [(-d.y, key::FORWARD), (d.y, key::BACK), (-d.x, key::LEFT), (d.x, key::RIGHT)]
                    {
                        if amount > 18. {
                            keys |= bit;
                        }
                    }
                }
            }
        }
        keys
    }
}

// Winit reports browser input in CSS pixels. A canvas's backing store can
// have a different density from the display, so use its actual layout size.
fn input_scale(window: &Window) -> Vec2 {
    #[cfg(target_arch = "wasm32")]
    if let Some(canvas) =
        web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("farsiege"))
    {
        let css = Vec2::new(canvas.client_width() as f32, canvas.client_height() as f32);
        if css.min_element() > 0. {
            return window.size() / css;
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = window;
    Vec2::ONE
}

pub fn read(
    mut events: MessageReader<WindowEvent>,
    session: ResMut<Session>,
    spots: Res<Hotspots>,
    window: Single<&Window>,
) {
    let session = session.into_inner();
    let play = session.page == Page::Play;
    let scale = crate::hud::scale(&window, session);
    let pad = &mut session.touch;
    pad.look = Vec2::ZERO;
    pad.action = None;
    pad.taps = 0;
    if !play || !window.focused {
        pad.fingers.clear();
    }
    let editing_belt =
        matches!(session.page, Page::Menu | Page::Pause) && session.name_dialog.is_none() && window.focused;
    if !editing_belt {
        pad.drag = None;
    }
    let mut factor = None;
    let mut logical = |pos: Vec2| pos * *factor.get_or_insert_with(|| input_scale(&window));
    for event in events.read() {
        if let WindowEvent::MouseButtonInput(e) = event
            && e.state.is_pressed()
            && pad.active
            && !pad.pinned
            && pad.fingers.is_empty()
            && pad.drag.is_none()
        {
            *pad = TouchPad::default();
        }
        if editing_belt {
            let pointer = match event {
                WindowEvent::TouchInput(e) => Some((Some(e.id), e.phase, logical(e.position))),
                WindowEvent::CursorMoved(e) => Some((None, TouchPhase::Moved, logical(e.position))),
                WindowEvent::CursorLeft(_) => Some((None, TouchPhase::Canceled, Vec2::ZERO)),
                WindowEvent::MouseButtonInput(e) if e.button == MouseButton::Left => {
                    let phase = if e.state.is_pressed() { TouchPhase::Started } else { TouchPhase::Ended };
                    session.cursor.map(|pos| (None, phase, pos))
                }
                _ => None,
            };
            if let Some((finger, phase, pos)) = pointer {
                if phase == TouchPhase::Started
                    && pad.drag.is_none()
                    && let Some(Action::BeltSlot(slot)) = spots.at(pos)
                {
                    pad.drag = Some(BeltDrag { slot, pos, finger });
                    // Consume the press even if the pointer moves off the slot in this frame.
                    pad.action = Some(Action::BeltSlot(slot));
                } else if let Some(drag) = &mut pad.drag
                    && drag.finger == finger
                {
                    drag.pos = pos;
                    if phase == TouchPhase::Ended || phase == TouchPhase::Canceled {
                        if phase == TouchPhase::Ended
                            && let Some(Action::BeltSlot(to)) = spots.at(pos)
                            && drag.slot != to
                        {
                            pad.action = Some(Action::SwapSlots(drag.slot, to));
                        }
                        pad.drag = None;
                    }
                }
            }
        }
        let event = match event {
            // Read the raw position before Window::cursor_position filters
            // coordinates outside the backing store's logical bounds.
            WindowEvent::CursorMoved(e) => {
                session.cursor = Some(logical(e.position));
                continue;
            }
            WindowEvent::CursorLeft(_) => {
                session.cursor = None;
                continue;
            }
            WindowEvent::TouchInput(e) => e,
            _ => continue,
        };
        let pos = logical(event.position);
        let point = pos / scale;
        match event.phase {
            TouchPhase::Started => {
                pad.start(event.id, point, spots.at(pos), play, pos.x < window.width() * 0.44)
            }
            TouchPhase::Moved => pad.move_to(event.id, point),
            TouchPhase::Ended | TouchPhase::Canceled => {
                pad.fingers.remove(&event.id);
            }
        }
    }
    pad.keys = pad.held();
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ledge() -> Game {
        use rift_arena::world::Block;
        let mut game = Game::new();
        let player = &mut game.state.players[0];
        player.pos = Vec3::new(0.5, 25., 0.5);
        player.grounded = true;
        player.bricks = 4;
        player.tnt = 2;
        game.terrain.set(IVec3::new(0, 24, 0), Block::Stone);
        game
    }

    #[test]
    fn smart_action_prioritizes_bridge_then_melee_then_cannon_then_mining() {
        use rift_arena::world::Block;
        let mut game = ledge();
        game.terrain.set(IVec3::new(4, 26, 0), Block::Stone);
        let mut input = Input { yaw: 0., pitch: 0., ..default() };
        assert_eq!(game.suggested_item(0, input), Item::Axe);
        game.state.cannons[0].cell = IVec3::new(0, 25, 1);
        assert_eq!(game.suggested_item(0, input), Item::Tnt);
        game.state.players[1].pos = Vec3::new(2.5, 25., 0.5);
        assert_eq!(game.suggested_item(0, input), Item::Blade);
        input.keys = key::FORWARD;
        assert_eq!(game.suggested_item(0, input), Item::Brick);
        game.state.players[0].bricks = 0;
        assert_eq!(game.suggested_item(0, input), Item::Blade);
        game.state.players[1].pos.x = 6.;
        game.state.players[0].tnt = 0;
        assert_eq!(game.suggested_item(0, input), Item::Axe);
    }

    #[test]
    fn swing_can_become_a_bridge_but_manual_and_build_holds_stay_locked() {
        let game = ledge();
        let mut selection = Selection::Preview;
        let mut input = Input { keys: key::ACTION, yaw: 0., pitch: 0., ..default() };
        selection.update(&game, 0, &mut input, &mut 0);
        assert_eq!(input.item, Item::Blade);
        input.keys |= key::FORWARD;
        selection.update(&game, 0, &mut input, &mut 0);
        assert_eq!(input.item, Item::Brick);
        input.keys = key::ACTION;
        selection.update(&game, 0, &mut input, &mut 0);
        assert_eq!(input.item, Item::Brick);
        selection = Selection::Manual;
        input.item = Item::Bow;
        input.keys |= key::FORWARD;
        selection.update(&game, 0, &mut input, &mut 0);
        assert_eq!(input.item, Item::Bow);
        selection.release();
        input.keys = key::FORWARD;
        selection.update(&game, 0, &mut input, &mut 0);
        assert_eq!(input.item, Item::Brick);
    }

    #[test]
    fn approaching_a_cannon_requires_a_new_press_and_fires_only_once() {
        let mut game = ledge();
        let mut selection = Selection::Preview;
        let mut input = Input { keys: key::ACTION, ..default() };
        selection.update(&game, 0, &mut input, &mut 0);
        game.state.cannons[0].cell = IVec3::new(0, 25, 1);
        selection.update(&game, 0, &mut input, &mut 0);
        assert_eq!(input.item, Item::Blade);
        selection.release();
        input.keys = 0;
        selection.update(&game, 0, &mut input, &mut 0);
        assert_eq!(input.item, Item::Tnt);
        input.keys = key::ACTION;
        let mut taps = key::ACTION;
        selection.update(&game, 0, &mut input, &mut taps);
        assert_eq!(taps, key::ACTION);
        assert!(!input.held(key::ACTION));
        input.keys = key::ACTION;
        selection.update(&game, 0, &mut input, &mut 0);
        assert!(!input.held(key::ACTION));
    }

    #[test]
    fn drag_jump_and_keep_building_at_the_same_time() {
        let mut pad = TouchPad::default();
        pad.start(1, Vec2::ZERO, None, true, true);
        pad.start(2, Vec2::ZERO, Some(Action::Hold(key::ACTION)), true, false);
        pad.start(3, Vec2::ZERO, Some(Action::Hold(key::JUMP)), true, false);
        pad.move_to(1, Vec2::new(0., -100.));
        pad.move_to(2, Vec2::new(12., -20.));
        assert_eq!(pad.held(), key::FORWARD | key::ACTION | key::JUMP);
        assert!(pad.look.x > 0. && pad.look.y < 0.);
        pad.fingers.remove(&3);
        pad.crouch = true;
        assert_eq!(pad.held(), key::FORWARD | key::SNEAK | key::ACTION);
        assert_eq!(pad.taps, key::JUMP | key::ACTION);
        pad.reset();
        assert_eq!(pad.held() | pad.taps, 0);
        assert!(pad.active);
    }
}
