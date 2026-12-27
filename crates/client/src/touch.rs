//! Translate touches into the same short-lived inputs used by keyboard and mouse.
//! Each finger keeps the role it started with, even when it slides across a button.
use crate::{
    hud::Hotspots,
    session::{Action, Page, Session},
};
use bevy::{input::touch::TouchPhase, prelude::*, window::WindowEvent};
use rift_arena::key;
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

#[derive(Default)]
pub struct TouchPad {
    pub active: bool,
    pub pinned: bool,
    pub crouch: bool,
    pub roster: bool,
    pub action: Option<Action>,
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
        self.active = true;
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
                    if -d.y > 60. && !self.crouch {
                        keys |= key::SPRINT;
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
        web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("riftward"))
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
    let pad = &mut session.touch;
    pad.look = Vec2::ZERO;
    pad.action = None;
    pad.taps = 0;
    if !play || !window.focused {
        pad.fingers.clear();
    }
    let scale = crate::hud::scale(&window);
    let mut factor = None;
    let mut logical = |pos: Vec2| pos * *factor.get_or_insert_with(|| input_scale(&window));
    for event in events.read() {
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
            WindowEvent::MouseButtonInput(e)
                if e.state.is_pressed() && pad.active && !pad.pinned && pad.fingers.is_empty() =>
            {
                *pad = TouchPad::default();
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
    #[test]
    fn drag_jump_and_keep_building_at_the_same_time() {
        let mut pad = TouchPad::default();
        pad.start(1, Vec2::ZERO, None, true, true);
        pad.start(2, Vec2::ZERO, Some(Action::Hold(key::USE)), true, false);
        pad.start(3, Vec2::ZERO, Some(Action::Hold(key::JUMP)), true, false);
        pad.move_to(1, Vec2::new(0., -100.));
        pad.move_to(2, Vec2::new(12., -20.));
        assert_eq!(pad.held(), key::FORWARD | key::SPRINT | key::USE | key::JUMP);
        assert!(pad.look.x > 0. && pad.look.y < 0.);
        pad.fingers.remove(&3);
        pad.crouch = true;
        assert_eq!(pad.held(), key::FORWARD | key::SNEAK | key::USE);
        assert_eq!(pad.taps, key::JUMP | key::USE);
        pad.reset();
        assert_eq!(pad.held() | pad.taps, 0);
        assert!(pad.active);
    }
}
