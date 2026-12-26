//! Identical room paths, input commands and authoritative snapshots on every client.
use rift_arena::{Arena, Flag, Frame, Input, Mode, SLOTS};

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::Link;

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::Link;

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

fn room_url(base: &str, arena: Arena, mode: Mode, code: &str) -> String {
    format!(
        "{}/v{}/{}/{}/{}",
        base.trim_end_matches('/'),
        rift_arena::PROTOCOL_VERSION,
        arena.path(),
        mode.path(),
        code
    )
}

fn decode(text: &str, arena: Arena, mode: Mode) -> Result<Frame, String> {
    let frame: Frame = serde_json::from_str(text).map_err(|_| "Incompatible room data")?;
    if frame.state.mode != mode
        || frame.state.arena != arena
        || frame.state.practice
        || frame.state.players.len() != SLOTS
        || frame.seat.is_some_and(|id| id >= SLOTS)
        || frame.state.flags.iter().any(|f| matches!(f, Flag::Held(id) if *id>=SLOTS))
        || frame.state.players.iter().enumerate().any(|(i, p)| p.id != i || !p.pos.is_finite())
    {
        return Err("Invalid arena roster".into());
    }
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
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
        for arena in Arena::ALL {
            for mode in [Mode::Core, Mode::Flag] {
                let a = Link::start("ws://127.0.0.1:8787", arena, mode, "native-test");
                let b = Link::start("ws://127.0.0.1:8787", arena, mode, "native-test");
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
                assert_eq!(hello.state.mode, mode);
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
}
