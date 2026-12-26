//! Translate touches into the same short-lived inputs used by keyboard and mouse.
//! Each finger keeps the role it started with, even when it slides across a button.
use crate::{
    hud::Hotspots,
    session::{Action, Page, Session},
};
use bevy::{
    input::touch::{TouchInput, TouchPhase},
    prelude::*,
};
use rift_arena::key;
use std::collections::BTreeMap;

enum Finger {
    Stick { origin: Vec2, offset: Vec2 },
    Aim { previous: Vec2, key: u16 },
}

#[derive(Default)]
pub struct TouchPad {
    pub active: bool,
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
        *self = Self { active: self.active, ..default() };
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

pub fn read(
    mut touches: MessageReader<TouchInput>,
    mut session: ResMut<Session>,
    spots: Res<Hotspots>,
    window: Single<&Window>,
) {
    let play = session.page == Page::Play;
    let pad = &mut session.touch;
    pad.look = Vec2::ZERO;
    pad.action = None;
    pad.taps = 0;
    if !play || !window.focused {
        pad.fingers.clear();
    }
    let scale = crate::hud::scale(&window);
    for event in touches.read() {
        let point = event.position / scale;
        match event.phase {
            TouchPhase::Started => pad.start(
                event.id,
                point,
                spots.at(event.position),
                play,
                event.position.x < window.width() * 0.44,
            ),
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
