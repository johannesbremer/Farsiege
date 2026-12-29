//! Identical room paths, input commands and authoritative snapshots on every client.
use crate::locale::Texts;
use rift_arena::{Arena, Flag, Frame, Input, Mode, Shot, ShotKind, wire, world::Edit};
use std::collections::BTreeMap;

// Defer translation until the receiving client displays the failure.
#[derive(Debug)]
pub enum Failure {
    UpdateRequired,
    Label(fn(&Texts) -> &str),
    Detail(String),
}
impl Failure {
    fn closed(code: u16, reason: &str) -> Self {
        match code {
            4001 => Self::UpdateRequired,
            4002 => Self::Label(Texts::server_outdated),
            _ if reason.is_empty() => Self::Label(Texts::room_closed),
            _ => Self::Detail(reason.to_owned()),
        }
    }

    pub fn display(self, lang: &Texts) -> String {
        match self {
            Self::UpdateRequired => lang.update_required().into(),
            Self::Label(label) => label(lang).into(),
            Self::Detail(reason) => reason,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::Link;

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::Link;

// Player state is absolute, terrain edits are incremental. If rendering stalls,
// retain the newest state and the last write to every changed cell. Storage is
// bounded by the map, independent of how many snapshots arrived in between.
#[derive(Default)]
struct Pending {
    latest: Option<Frame>,
    round: u32,
    arrows: BTreeMap<u32, Shot>,
    edits: BTreeMap<[i32; 3], Edit>,
    error: Option<Failure>,
}

impl Pending {
    fn push(&mut self, mut frame: Frame) {
        // Apply every delta, even when several frames arrive between renders.
        if frame.seat.is_some() || self.round != frame.state.round {
            self.arrows.clear();
            self.round = frame.state.round;
        }
        for id in frame.removed_arrows.drain(..) {
            self.arrows.remove(&id);
        }
        frame.state.shots.retain(|shot| {
            if shot.kind != ShotKind::Embedded {
                return true;
            }
            self.arrows.insert(shot.id, shot.clone());
            false
        });
        if let Some(mut previous) = self.latest.take() {
            if frame.seat.is_some() || previous.state.round != frame.state.round {
                self.edits.clear();
            } else {
                previous.events.append(&mut frame.events);
                frame.events = previous.events;
            }
            // A welcome can arrive during the same render interval as a rematch.
            frame.seat = frame.seat.or(previous.seat);
        }
        for edit in frame.edits.drain(..) {
            self.edits.insert(edit.0.to_array(), edit);
        }
        // Avoid playing a whole backlog of transient effects at once.
        frame.events.drain(..frame.events.len().saturating_sub(64));
        self.latest = Some(frame);
    }

    fn take(&mut self) -> Result<Option<Frame>, Failure> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        let Some(mut frame) = self.latest.take() else {
            return Ok(None);
        };
        frame.state.shots.extend(self.arrows.values().cloned());
        frame.edits.extend(std::mem::take(&mut self.edits).into_values());
        Ok(Some(frame))
    }
}

pub fn valid_room(code: &str) -> bool {
    (1..=24).contains(&code.len())
        && code.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn valid_server(base: &str) -> bool {
    let Ok(url) = base.parse::<http::Uri>() else {
        return false;
    };
    matches!(url.scheme_str(), Some("ws" | "wss"))
        && url.authority().is_some_and(|host| !host.as_str().contains('@') && !host.host().is_empty())
        && url.query().is_none()
        && url.path() == "/"
        && !base.contains('#')
}

fn room_url(base: &str, arena: Arena, mode: Mode, code: &str, skill: rift_arena::BotSkill) -> String {
    let mut url = format!(
        "{}/v{}/{}/{}/{}",
        base.trim_end_matches('/'),
        rift_arena::PROTOCOL_VERSION,
        arena.path(),
        mode.path(),
        code
    );
    if skill != rift_arena::BotSkill::Normal {
        url.push_str("?bots=");
        url.push_str(skill.label());
    }
    url
}

// Apply every player patch in socket order, before Pending coalesces render frames.
fn decode(
    decoder: &mut wire::Decoder,
    bytes: &[u8],
    arena: Arena,
    mode: Mode,
) -> Result<(Option<Frame>, &'static str), Failure> {
    let frame = match decoder.decode(bytes) {
        Ok(frame) => frame,
        Err(wire::DecodeError::Resync) => return Ok((None, "resync")),
        Err(wire::DecodeError::Waiting) => return Ok((None, "ack")),
        Err(wire::DecodeError::Invalid) => return Err(Failure::Label(Texts::roster_error)),
    };
    if frame.edits.iter().any(|e| !arena.contains(e.0)) {
        return Err(Failure::Label(Texts::terrain_error));
    }
    if frame.state.mode != mode
        || frame.state.arena != arena
        || frame.state.practice
        || frame.state.seats.len() != arena.slots()
        || frame.state.players.len() != arena.slots()
        || frame.state.seats.iter().flatten().any(|s| s.player.is_some_and(|p| p >= arena.slots()))
        || frame.seat.is_some_and(|id| id >= arena.slots())
        || frame.state.flags.iter().any(|f| matches!(f, Flag::Held(id) if *id>=arena.slots()))
        || frame.state.players.iter().enumerate().any(|(i, p)| p.id != i || !p.pos.is_finite())
    {
        return Err(Failure::Label(Texts::roster_error));
    }
    Ok((Some(frame), "ack"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::IVec3;
    use rift_arena::world::Terrain;
    use rift_arena::{Effect, Event, Game, world::Block};
    use std::time::{Duration, Instant};

    #[test]
    fn only_an_outdated_client_prompts_an_update() {
        let lang = Texts::new("en");
        assert!(matches!(Failure::closed(4001, ""), Failure::UpdateRequired));
        assert_eq!(Failure::closed(4002, "").display(&lang), lang.server_outdated());
        assert_eq!(Failure::closed(1001, "Idle").display(&lang), "Idle");
    }

    #[test]
    fn embedded_arrows_survive_coalescing_but_not_removal_or_rematch() {
        let mut game = Game::new(Mode::Flag);
        let mut pending = Pending::default();
        let arrow = Shot {
            id: 7,
            owner: 0,
            kind: ShotKind::Embedded,
            pos: Default::default(),
            vel: Default::default(),
            fuse: 1800,
        };
        let mut welcome = game.welcome(0);
        welcome.state.shots.push(arrow.clone());
        pending.push(welcome);
        let mut impact = game.frame();
        impact.state.shots.push(arrow.clone());
        pending.push(impact);
        pending.push(game.frame());
        assert_eq!(pending.take().unwrap().unwrap().state.shots.len(), 1);
        pending.push(game.frame());
        assert_eq!(pending.take().unwrap().unwrap().state.shots[0].id, 7);
        let mut removed = game.frame();
        removed.removed_arrows.push(7);
        pending.push(removed);
        pending.push(game.frame());
        assert!(pending.take().unwrap().unwrap().state.shots.is_empty());
        game.state.shots.push(arrow);
        pending.push(game.frame());
        game.restart();
        pending.push(game.frame());
        assert!(pending.take().unwrap().unwrap().state.shots.is_empty());
    }

    #[test]
    fn stalled_renderer_receives_the_same_map_as_a_fresh_join() {
        let mut game = Game::on_map(Mode::Flag, Arena::Breakwater);
        let seat = game.join().unwrap();
        let mut pending = Pending::default();
        let at = IVec3::new(0, 27, 0);
        game.terrain.set(at, Block::Tide);
        pending.push(game.welcome(seat));
        for i in 0..120 {
            game.step();
            game.step();
            game.terrain.set(at, if i % 2 == 0 { Block::Flare } else { Block::Air });
            let mut frame = game.frame();
            frame.events.push(Event { kind: Effect::Place, pos: at.as_vec3(), actor: seat, target: None });
            pending.push(frame);
        }
        let latest = pending.take().unwrap().unwrap();
        assert_eq!(latest.seat, Some(seat));
        assert_eq!(latest.state.tick, 240);
        assert_eq!(latest.events.len(), 64);
        assert_eq!(latest.edits.iter().filter(|e| e.0 == at).count(), 1);
        let mut replica = Terrain::on_map(Mode::Flag, Arena::Breakwater);
        for edit in latest.edits {
            replica.apply(edit);
        }
        assert_eq!(replica.patch(), game.welcome(seat).edits);
        assert!(pending.take().unwrap().is_none());
    }

    #[test]
    fn queued_rematch_preserves_the_seat_and_discards_the_old_round() {
        let mut game = Game::new(Mode::Core);
        game.join();
        let seat = game.join().unwrap();
        let mut pending = Pending::default();
        pending.push(game.welcome(seat));
        game.terrain.set(IVec3::new(0, 24, 1), Block::Tide);
        pending.push(game.frame());
        game.restart();
        game.terrain.set(IVec3::new(0, 22, 1), Block::Flare);
        pending.push(game.frame());
        let next = pending.take().unwrap().unwrap();
        assert_eq!(next.seat, Some(seat));
        assert_eq!(next.state.round, 2);
        assert_eq!(next.edits, game.terrain.patch());
        assert!(!next.state.players[seat].bot);
    }

    #[test]
    fn out_of_map_edits_cannot_fill_the_pending_patch() {
        let mut frame = Game::new(Mode::Core).welcome(0);
        frame.edits.push(Edit(IVec3::MAX, Block::Tide, None));
        let packet = wire::Encoder::default().packet(frame);
        let mut raw = Vec::new();
        packet.write(&mut raw);
        let mut bytes = Vec::new();
        wire::compress(&raw, &mut bytes);
        assert!(decode(&mut wire::Decoder::default(), &bytes, Arena::Sunvault, Mode::Core).is_err());
    }

    #[test]
    fn valid_codes_match_the_worker_route() {
        for s in ["a", "123", "sun-vault"] {
            assert!(valid_room(s));
        }
        for s in ["", "RIFT", "a/b", "invalid?", "1234567890123456789012345"] {
            assert!(!valid_room(s));
        }
    }

    #[test]
    fn server_field_takes_websocket_origins() {
        for base in ["ws://127.0.0.1:8787", "ws://localhost:9000/", "wss://my-worker.example.org"] {
            assert!(valid_server(base), "{base}");
        }
        for base in
            ["", "http://insecure", "wss://", "wss://example.org/room", "ws://name@local", "ws://host/?id=4"]
        {
            assert!(!valid_server(base), "{base}");
        }
    }

    #[test]
    #[ignore = "start npm --prefix worker run dev first"]
    fn native_clients_share_an_authoritative_match() {
        for arena in Arena::CLASSIC {
            let mode = Mode::Flag;
            let a = Link::start("ws://127.0.0.1:8787", arena, mode, "native-test", Default::default());
            let b = Link::start("ws://127.0.0.1:8787", arena, mode, "native-test", Default::default());
            let wait = |client: &Link| {
                let start = Instant::now();
                loop {
                    if let Some(frame) = client.try_frame().unwrap() {
                        break frame;
                    }
                    assert!(start.elapsed() < Duration::from_secs(6));
                    std::thread::sleep(Duration::from_millis(10));
                }
            };
            let id = wait(&a).seat.unwrap();
            let hello = wait(&b);
            assert_ne!(hello.seat, Some(id));
            assert!(a.submit(Input { team: Some(rift_arena::TeamChoice::Tide), ..Input::default() }));
            assert!(b.submit(Input { team: Some(rift_arena::TeamChoice::Flare), ..Input::default() }));
            let id = 0;
            assert_eq!(hello.state.mode, mode);
            assert!(hello.state.countdown > 0);
            let start = Instant::now();
            while wait(&b).state.countdown > 0 {
                assert!(start.elapsed() < Duration::from_secs(16));
            }
            assert!(a.submit(Input {
                seq: 10,
                keys: 1,
                craft: Some(rift_arena::Recipe::Stairs),
                ..Input::default()
            }));
            let mut observed = false;
            for _ in 0..15 {
                let frame = wait(&b);
                if frame.state.players[id].ack == 10 {
                    assert!(frame.state.players[id].pos.x > rift_arena::world::spawn(id).x);
                    assert_eq!(frame.state.players[id].pack.stairs, 8);
                    assert_eq!(frame.state.players[id].bricks, rift_arena::MAX_BRICKS - 8);
                    observed = true;
                    break;
                }
            }
            assert!(observed);
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod performance;
