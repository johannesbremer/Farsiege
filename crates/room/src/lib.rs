//! Small ABI for a single Durable Object. Each room instantiates its own Wasm module.
//! The caller can write only the fixed input buffer and copies output before the next call.
use rift_arena::{Arena, Frame, Game, HZ, Input, Mode};
use std::cell::RefCell;

const INPUT_CAP: usize = 256;

struct Room {
    game: Game,
    input: [u8; INPUT_CAP],
    output: Vec<u8>,
}

impl Room {
    fn new(mode: Mode, arena: Arena) -> Self {
        // Worker calls init for the first connection after a room becomes empty.
        // Subsequent joins and automatic rematches never re-arm this countdown.
        let mut game = Game::on_map(mode, arena);
        game.state.countdown = 10 * HZ;
        Self { game, input: [0; INPUT_CAP], output: Vec::new() }
    }

    fn send(&mut self, frame: Frame) -> *const u8 {
        self.output.clear();
        serde_json::to_writer(&mut self.output, &frame).expect("a game frame is serializable");
        self.output.as_ptr()
    }

    fn handle(&mut self, seat: usize, len: usize) -> bool {
        let Some(bytes) = self.input.get(..len) else {
            return false;
        };
        let Ok(input) = serde_json::from_slice::<Input>(bytes) else {
            return false;
        };
        self.game.input(seat, input)
    }
}

thread_local! {
    static ROOM: RefCell<Room> = RefCell::new(Room::new(Mode::Core,Arena::default()));
}

#[unsafe(no_mangle)]
pub extern "C" fn protocol() -> u32 {
    rift_arena::PROTOCOL_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn init(flag: u32, breakwater: u32) -> u32 {
    let arena = if breakwater == 1 { Arena::Breakwater } else { Arena::Sunvault };
    ROOM.with_borrow_mut(|r| *r = Room::new(if flag == 1 { Mode::Flag } else { Mode::Core }, arena));
    HZ
}

#[unsafe(no_mangle)]
pub extern "C" fn join() -> i32 {
    ROOM.with_borrow_mut(|r| r.game.join().map_or(-1, |id| id as i32))
}

#[unsafe(no_mangle)]
pub extern "C" fn leave(seat: usize) {
    ROOM.with_borrow_mut(|r| r.game.leave(seat));
}

#[unsafe(no_mangle)]
pub extern "C" fn input_capacity() -> usize {
    INPUT_CAP
}

#[unsafe(no_mangle)]
pub extern "C" fn input_ptr() -> *mut u8 {
    ROOM.with_borrow_mut(|r| r.input.as_mut_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn command(seat: usize, len: usize) -> bool {
    ROOM.with_borrow_mut(|r| r.handle(seat, len))
}

#[unsafe(no_mangle)]
pub extern "C" fn welcome(seat: usize) -> *const u8 {
    ROOM.with_borrow_mut(|r| {
        let frame = r.game.welcome(seat);
        r.send(frame)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn advance(steps: usize) -> *const u8 {
    ROOM.with_borrow_mut(|r| {
        // Sample controls every tick. Keep edits and effects until the next 15 Hz snapshot.
        let mut broadcast = false;
        for _ in 0..steps.min(4) {
            r.game.step();
            broadcast |= (r.game.state.tick + r.game.state.countdown).is_multiple_of(2);
        }
        if !broadcast {
            return std::ptr::null();
        }
        let frame = r.game.frame();
        r.send(frame)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn output_len() -> usize {
    ROOM.with_borrow(|r| r.output.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_sampled_between_snapshots_without_losing_edits() {
        use rift_arena::{Item, key};
        init(0, 0);
        let id = join() as usize;
        for _ in 0..10 * HZ / 2 {
            assert!(!advance(2).is_null());
        }
        let mut cmd = Input { seq: 1, keys: key::USE, pitch: -0.38, item: Item::Brick, ..Input::default() };
        ROOM.with_borrow_mut(|r| assert!(r.game.input(id, cmd)));
        assert!(advance(1).is_null());
        cmd.seq = 2;
        cmd.keys = 0;
        ROOM.with_borrow_mut(|r| assert!(r.game.input(id, cmd)));
        assert!(!advance(1).is_null());
        ROOM.with_borrow(|r| {
            let frame: Frame = serde_json::from_slice(&r.output).unwrap();
            assert_eq!(frame.state.tick, 2);
            assert_eq!(frame.state.players[id].ack, 2);
            assert!(frame.edits.iter().any(|e| e.1 == rift_arena::world::Block::Tide));
            assert!(frame.events.iter().any(|e| e.actor == id && e.kind == rift_arena::Effect::Place));
        });
        assert!(!advance(12).is_null());
        ROOM.with_borrow(|r| assert_eq!(r.game.state.tick, 6));
    }

    #[test]
    fn only_inputs_for_connected_seats_are_accepted() {
        let mut r = Room::new(Mode::Flag, Arena::default());
        let id = r.game.join().unwrap();
        let data = serde_json::to_vec(&Input::default()).unwrap();
        r.input[..data.len()].copy_from_slice(&data);
        assert!(r.handle(id, data.len()));
        assert!(!r.handle(id + 1, data.len()));
        assert!(!r.handle(id, INPUT_CAP + 1));
        assert!(!r.handle(id, 2));
        let bad = br#"{"seq":5,"keys":0,"yaw":1,"pitch":0,"item":"Axe","pos":[99,0,0]}"#;
        r.input[..bad.len()].copy_from_slice(bad);
        assert!(!r.handle(id, bad.len()));
        r.game.leave(id);
        assert!(!r.handle(id, data.len()));
    }
}
