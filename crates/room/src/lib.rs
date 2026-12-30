//! Small ABI for a single Durable Object. Each room instantiates its own Wasm module.
//! The caller can write only the fixed input buffer and copies output before the next call.
use rift_arena::{Arena, Frame, Game, HZ, Input, Seat, ShotKind, Team, TeamChoice, wire};
use std::{cell::RefCell, collections::BTreeSet};

const INPUT_CAP: usize = 256;

struct Room {
    game: Game,
    seed: u32,
    input: [u8; INPUT_CAP],
    output: Vec<u8>,
    encoder: wire::Encoder,
    raw: Vec<u8>,
    round: u32,
    broadcast_arrows: BTreeSet<u32>,
    welcomed_arrows: BTreeSet<u32>,
}

impl Room {
    fn new(arena: Arena) -> Self {
        // Worker calls init for the first connection after a room becomes empty.
        // Subsequent joins and automatic rematches never re-arm this countdown.
        let mut game = Game::on_map(arena);
        game.state.countdown = 10 * HZ;
        Self {
            game,
            seed: 1,
            input: [0; INPUT_CAP],
            output: Vec::new(),
            encoder: wire::Encoder::default(),
            raw: Vec::new(),
            round: 1,
            broadcast_arrows: BTreeSet::new(),
            welcomed_arrows: BTreeSet::new(),
        }
    }

    fn join(&mut self) -> Option<usize> {
        let state = &mut self.game.state;
        let id = state.seats.iter().position(Option::is_none)?;
        state.seats[id] = Some(Seat { player: None, required: state.countdown <= 3 * HZ, ..Seat::default() });
        Some(id)
    }

    fn leave(&mut self, id: usize) {
        if let Some(player) = self.game.state.seats.get_mut(id).and_then(Option::take).and_then(|s| s.player)
        {
            self.game.leave(player);
            if self.game.state.countdown == 0 && !self.has_players() {
                self.game.restart();
            }
        }
    }

    fn choose(&mut self, id: usize, choice: TeamChoice) {
        let Some(mut seat) = self.game.state.seats[id] else { return };
        if seat.name_taken || (seat.player.is_some() && self.game.state.countdown == 0) {
            return;
        }
        seat.random = choice == TeamChoice::Random;
        let team = match choice {
            TeamChoice::Tide => Team::Tide,
            TeamChoice::Flare => Team::Flare,
            TeamChoice::Random => {
                // Each room gets a fresh seed from the Worker.
                self.seed ^= self.seed << 13;
                self.seed ^= self.seed >> 17;
                self.seed ^= self.seed << 5;
                Team::of(self.seed as usize)
            }
        };
        if seat.player.map(Team::of) == Some(team) {
            self.game.state.seats[id] = Some(seat);
            return;
        }
        let mut next = self.game.join_on(team);
        if next.is_none() && choice == TeamChoice::Random && seat.player.is_none() {
            next = self.game.join_on(team.other());
        }
        if let Some(player) = next {
            if let Some(old) = seat.player {
                self.game.leave(old);
            }
            self.game.state.players[player].custom_name = seat.name;
            self.game.state.seats[id] = Some(Seat { player: Some(player), ..seat });
        } else if seat.random {
            self.game.state.seats[id] = Some(seat);
        }
    }

    fn has_players(&self) -> bool {
        self.game.state.seats.iter().flatten().any(|seat| seat.player.is_some())
    }

    fn step(&mut self) {
        // Team selection can keep the room connected after the last player leaves.
        if self.game.state.countdown == 0 && !self.has_players() {
            return;
        }
        let starting = self.game.state.countdown == 1;
        self.game.step();
        if starting {
            for id in 0..self.game.state.seats.len() {
                if self.game.state.seats[id].is_some_and(|s| !s.required && s.player.is_none()) {
                    self.choose(id, TeamChoice::Random);
                }
            }
        }
    }

    fn snapshot(&mut self, seat: Option<usize>) -> Frame {
        if self.round != self.game.state.round {
            self.round = self.game.state.round;
            self.broadcast_arrows.clear();
            self.welcomed_arrows.clear();
        }
        let embedded = self.game.state.shots.iter().filter(|s| s.kind == ShotKind::Embedded).map(|s| s.id);
        if let Some(id) = seat {
            // An arrow can land and disappear between broadcasts while a player joins.
            // Remember it for removals without suppressing its first broadcast to everyone else.
            self.welcomed_arrows.extend(embedded);
            return self.game.welcome(id);
        }
        let current: BTreeSet<_> = embedded.collect();
        let mut frame = self.game.frame();
        frame.state.shots.retain(|s| s.kind != ShotKind::Embedded || !self.broadcast_arrows.contains(&s.id));
        self.broadcast_arrows.append(&mut self.welcomed_arrows);
        frame.removed_arrows.extend(self.broadcast_arrows.difference(&current));
        self.broadcast_arrows = current;
        frame
    }

    fn encode(&mut self, frame: Frame) {
        self.encoder.packet(frame).write(&mut self.raw);
    }

    fn send(&mut self, frame: Frame) -> *const u8 {
        self.encode(frame);
        wire::compress(&self.raw, &mut self.output);
        self.output.as_ptr()
    }

    fn handle(&mut self, seat: usize, len: usize) -> bool {
        let Some(bytes) = self.input.get(..len) else {
            return false;
        };
        let Ok(input) = serde_json::from_slice::<Input>(bytes) else {
            return false;
        };
        let Some(Some(connection)) = self.game.state.seats.get(seat) else {
            return false;
        };
        if !input.valid() {
            return false;
        }
        if let Some(name) = input.name {
            let state = &mut self.game.state;
            // Reserve bot labels even while their slots are occupied by humans.
            let taken = state.seats.iter().enumerate().any(|(id, other)| {
                id != seat
                    && other
                        .and_then(|s| s.name)
                        .is_some_and(|n| n.as_str().eq_ignore_ascii_case(name.as_str()))
            }) || (state.skill != rift_arena::BotSkill::Off
                && state
                    .players
                    .iter()
                    .any(|p| rift_arena::Player::slot_name(p.id, true).eq_ignore_ascii_case(name.as_str())));
            let connection = state.seats[seat].as_mut().unwrap();
            connection.name_revision = connection.name_revision.wrapping_add(1);
            connection.name_taken = taken;
            if !taken {
                connection.name = Some(name);
                if let Some(id) = connection.player {
                    state.players[id].custom_name = Some(name);
                }
            }
            return true;
        }
        if let Some(choice) = input.team {
            self.choose(seat, choice);
            return true;
        }
        connection.player.is_none_or(|player| self.game.input(player, input))
    }
}

thread_local! {
    static ROOM: RefCell<Room> = RefCell::new(Room::new(Arena::default()));
}

#[unsafe(no_mangle)]
pub extern "C" fn protocol() -> u32 {
    rift_arena::PROTOCOL_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn init(map: u32, seed: u32, skill: u32) -> u32 {
    let arena = Arena::ALL.get(map as usize).copied().unwrap_or_default();
    ROOM.with_borrow_mut(|r| {
        let mut fresh = Room::new(arena);
        let skill = match skill {
            1 => rift_arena::BotSkill::Off,
            2 => rift_arena::BotSkill::Easy,
            3 => rift_arena::BotSkill::Hard,
            _ => rift_arena::BotSkill::Normal,
        };
        fresh.game = fresh.game.with_skill(skill);
        *r = fresh;
        r.seed = seed.max(1);
    });
    HZ
}

#[unsafe(no_mangle)]
pub extern "C" fn join() -> i32 {
    ROOM.with_borrow_mut(|r| r.join().map_or(-1, |id| id as i32))
}

#[unsafe(no_mangle)]
pub extern "C" fn leave(seat: usize) {
    ROOM.with_borrow_mut(|r| r.leave(seat));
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
        let frame = r.snapshot(Some(seat));
        r.send(frame)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn advance(steps: usize) -> *const u8 {
    ROOM.with_borrow_mut(|r| {
        // Sample controls every tick. Keep edits and effects until the next 15 Hz snapshot.
        let mut broadcast = false;
        for _ in 0..steps.min(4) {
            r.step();
            broadcast |= (r.game.state.tick + r.game.state.countdown).is_multiple_of(2);
        }
        if !broadcast {
            return std::ptr::null();
        }
        let frame = r.snapshot(None);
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
    fn embedded_arrows_are_incremental_even_when_someone_joins_between_frames() {
        let mut room = Room::new(Arena::default());
        let arrow = rift_arena::Shot {
            id: 1,
            owner: 0,
            kind: ShotKind::Embedded,
            pos: Default::default(),
            vel: Default::default(),
            fuse: 1800,
        };
        room.game.state.shots.push(arrow.clone());
        assert_eq!(room.snapshot(Some(0)).state.shots.len(), 1);
        assert_eq!(room.snapshot(None).state.shots.len(), 1);
        assert!(room.snapshot(None).state.shots.is_empty());
        room.game.state.shots.push(rift_arena::Shot { id: 2, ..arrow.clone() });
        assert_eq!(room.snapshot(Some(1)).state.shots.len(), 2);
        room.game.state.shots.clear();
        assert_eq!(room.snapshot(None).removed_arrows, [1, 2]);
        assert!(room.snapshot(None).removed_arrows.is_empty());
        room.game.state.shots.push(arrow.clone());
        room.snapshot(None);
        room.game.restart();
        room.game.state.shots.push(arrow);
        assert_eq!(room.snapshot(None).state.shots.len(), 1);
    }

    fn rename(room: &mut Room, id: usize, name: &str) -> bool {
        let mut data = serde_json::to_value(Input::default()).unwrap();
        data["name"] = name.into();
        let data = serde_json::to_vec(&data).unwrap();
        room.input[..data.len()].copy_from_slice(&data);
        room.handle(id, data.len())
    }

    #[test]
    fn names_are_reserved_before_team_choice_and_released_on_disconnect() {
        let mut room = Room::new(Arena::default());
        let a = room.join().unwrap();
        let b = room.join().unwrap();
        for bad in ["", "a b", "bad\n", "12345678901234567"] {
            assert!(!rename(&mut room, a, bad));
        }
        assert!(rename(&mut room, a, "bot-1"));
        assert!(room.game.state.seats[a].unwrap().name_taken);
        assert!(rename(&mut room, a, "Ace_1"));
        assert!(rename(&mut room, b, "ACE_1"));
        assert!(room.game.state.seats[b].unwrap().name_taken);
        room.choose(b, TeamChoice::Tide);
        room.game.state.countdown = 1;
        room.step();
        assert!(room.game.state.seats[b].unwrap().player.is_none());
        let player = room.game.state.seats[a].unwrap().player.unwrap();
        assert_eq!(room.game.state.players[player].name(), "Ace_1");
        room.leave(a);
        assert!(rename(&mut room, b, "ACE_1"));
        assert!(!room.game.state.seats[b].unwrap().name_taken);
        room.choose(b, TeamChoice::Tide);
        assert!(room.game.state.seats[b].unwrap().player.is_some());
    }

    #[test]
    fn rejected_rename_keeps_the_old_name_and_success_survives_respawn_and_rematch() {
        let mut room = Room::new(Arena::default());
        let a = room.join().unwrap();
        let b = room.join().unwrap();
        assert!(rename(&mut room, a, "Red"));
        assert!(rename(&mut room, b, "Blue"));
        room.choose(a, TeamChoice::Tide);
        room.choose(a, TeamChoice::Flare);
        let id = room.game.state.seats[a].unwrap().player.unwrap();
        assert_eq!(room.game.state.players[id].name(), "Red");
        room.game.state.countdown = 0;
        assert!(rename(&mut room, a, "blue"));
        assert_eq!(room.game.state.players[id].name(), "Red");
        assert!(rename(&mut room, a, "New-Name"));
        assert_eq!(room.game.state.seats[a].unwrap().name_revision, 3);
        assert!(rename(&mut room, b, "Red"));
        assert!(!room.game.state.seats[b].unwrap().name_taken);
        room.game.state.players[id].hp = 0;
        room.game.state.players[id].respawn = 1;
        room.step();
        assert!(room.game.state.players[id].alive());
        assert_eq!(room.game.state.players[id].name(), "New-Name");
        room.game.restart();
        assert_eq!(room.game.state.players[id].name(), "New-Name");
    }

    #[test]
    fn commands_are_sampled_between_snapshots_without_losing_edits() {
        use rift_arena::{Item, key};
        init(0, 1, 0);
        let id = join() as usize;
        ROOM.with_borrow_mut(|r| r.choose(id, TeamChoice::Tide));
        let mut decoder = wire::Decoder::default();
        let mut receive = || ROOM.with_borrow(|r| decoder.decode(&r.output).unwrap());
        welcome(id);
        receive();
        for _ in 0..10 * HZ / 2 {
            assert!(!advance(2).is_null());
            receive();
        }
        let mut cmd =
            Input { seq: 1, keys: key::ACTION, pitch: -0.38, item: Item::Brick, ..Input::default() };
        ROOM.with_borrow_mut(|r| assert!(r.game.input(id, cmd)));
        assert!(advance(1).is_null());
        cmd.seq = 2;
        cmd.keys = 0;
        ROOM.with_borrow_mut(|r| assert!(r.game.input(id, cmd)));
        assert!(!advance(1).is_null());
        let frame = receive();
        assert_eq!(frame.state.tick, 2);
        assert_eq!(frame.state.players[id].ack, 2);
        assert!(frame.edits.iter().any(|e| e.1 == rift_arena::world::Block::Tide));
        assert!(frame.events.iter().any(|e| e.actor == id && e.kind == rift_arena::Effect::Place));

        assert!(!advance(12).is_null());
        ROOM.with_borrow(|r| assert_eq!(r.game.state.tick, 6));
    }

    #[test]
    fn only_inputs_for_connected_seats_are_accepted() {
        let mut r = Room::new(Arena::default());
        let id = r.join().unwrap();
        let data = serde_json::to_vec(&Input::default()).unwrap();
        r.input[..data.len()].copy_from_slice(&data);
        assert!(r.handle(id, data.len()));
        assert!(!r.handle(id + 1, data.len()));
        assert!(!r.handle(id, INPUT_CAP + 1));
        assert!(!r.handle(id, 2));
        let bad = br#"{"seq":5,"keys":0,"yaw":1,"pitch":0,"item":"Axe","pos":[99,0,0]}"#;
        r.input[..bad.len()].copy_from_slice(bad);
        assert!(!r.handle(id, bad.len()));
        r.leave(id);
        assert!(!r.handle(id, data.len()));
    }

    #[test]
    fn last_player_leaving_resets_the_round_for_waiting_connections() {
        let mut room = Room::new(Arena::default());
        room.game.state.countdown = 0;
        let a = room.join().unwrap();
        let b = room.join().unwrap();
        let waiting = room.join().unwrap();
        room.choose(a, TeamChoice::Tide);
        room.choose(b, TeamChoice::Flare);
        room.step();
        room.game.state.scores = [2, 1];
        assert!(room.game.terrain.set([0, 20, 0].into(), rift_arena::world::Block::Tide));
        room.leave(a);
        assert_eq!(room.game.state.scores, [2, 1]);
        assert!(!room.snapshot(Some(waiting)).edits.is_empty());
        room.leave(b);
        room.step();
        let fresh = room.snapshot(Some(waiting));
        assert!(fresh.edits.is_empty());
        assert_eq!(fresh.state.round, 2);
        assert_eq!(fresh.state.tick, 0);
        assert_eq!(fresh.state.scores, [0, 0]);
        assert!(fresh.state.players.iter().all(|p| p.bot));
        room.choose(waiting, TeamChoice::Tide);
        room.step();
        assert_eq!(room.game.state.tick, 1);
    }

    #[test]
    fn only_early_arrivals_are_auto_assigned() {
        let mut r = Room::new(Arena::default());
        r.game.state.countdown = 3 * HZ + 1;
        let early = r.join().unwrap();
        r.step();
        let late = r.join().unwrap();
        for _ in 0..3 * HZ {
            r.step();
        }
        assert!(r.game.state.seats[early].unwrap().player.is_some());
        assert!(r.game.state.seats[late].unwrap().player.is_none());
        assert_eq!(r.game.state.players.iter().filter(|p| !p.bot).count(), 1);
        r.choose(late, TeamChoice::Flare);
        let selected = r.game.state.seats[late].unwrap().player.unwrap();
        assert_eq!(Team::of(selected), Team::Flare);
        r.choose(late, TeamChoice::Tide);
        assert_eq!(r.game.state.seats[late].unwrap().player, Some(selected));
        r.game.state.ended = Some(0);
        let spectator = r.join().unwrap();
        r.game.restart();
        assert!(r.game.state.seats[spectator].unwrap().required);
        assert!(r.game.state.seats[spectator].unwrap().player.is_none());
        r.choose(spectator, TeamChoice::Random);
        assert!(r.game.state.seats[spectator].unwrap().player.is_some());
        r.leave(late);
        assert!(r.game.state.players[selected].bot);
    }

    #[test]
    fn vacant_seats_stay_empty_until_a_player_joins() {
        init(0, 123, 1);
        let first = join() as usize;
        ROOM.with_borrow_mut(|r| {
            r.choose(first, TeamChoice::Flare);
            for _ in 0..12 * HZ {
                r.step();
            }
            assert!(r.game.state.players[1].human());
            assert!(!r.game.input(0, Input::default()));
            r.game.restart();
            let late = r.join().unwrap();
            r.choose(late, TeamChoice::Tide);
            assert!(r.game.state.players[0].human());
            r.leave(first);
            for _ in 0..5 * HZ {
                r.step();
            }
            assert!(r.game.state.players.iter().all(|p| !p.bot && (p.id == 0 || (p.vacant && !p.alive()))));
            r.game.restart();
            assert_eq!(r.game.state.players.iter().filter(|p| p.alive()).count(), 1);
        });
    }

    #[test]
    fn full_team_never_displaces_a_player() {
        let mut r = Room::new(Arena::default());
        for _ in 0..4 {
            let id = r.join().unwrap();
            r.choose(id, TeamChoice::Flare);
        }
        let id = r.join().unwrap();
        r.choose(id, TeamChoice::Flare);
        assert!(r.game.state.seats[id].unwrap().player.is_none());
        r.choose(id, TeamChoice::Random);
        assert_eq!(r.game.state.seats[id].unwrap().player, Some(0));
        r.choose(id, TeamChoice::Flare);
        assert_eq!(r.game.state.seats[id].unwrap().player, Some(0));
        r.leave(0);
        r.choose(id, TeamChoice::Flare);
        assert_eq!(r.game.state.seats[id].unwrap().player, Some(1));
        assert!(r.game.state.players[0].bot);
    }
}

#[cfg(test)]
mod traffic;
