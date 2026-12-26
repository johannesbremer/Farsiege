//! Browser sockets run on the event loop. Buffer a bounded number of snapshots
//! so a background tab never resumes play on an incomplete terrain patch.
use super::{Arena, Frame, Input, Mode, decode};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{CloseEvent, MessageEvent, WebSocket};
use web_time::Instant;

struct Inbox {
    frames: VecDeque<Result<Frame, String>>,
    received: Instant,
    overflow: bool,
}

pub struct Link {
    socket: Option<WebSocket>,
    inbox: Arc<Mutex<Inbox>>,
}

impl Link {
    pub fn start(base: &str, arena: Arena, mode: Mode, code: &str) -> Self {
        let url = super::room_url(base, arena, mode, code);
        let inbox = Arc::new(Mutex::new(Inbox {
            frames: VecDeque::new(),
            received: Instant::now(),
            overflow: false,
        }));
        let socket = WebSocket::new(&url).ok();
        if let Some(ws) = &socket {
            let buffer = inbox.clone();
            let receive = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
                let mut queue = buffer.lock().unwrap();
                if queue.frames.len() >= 50 {
                    queue.overflow = true;
                    return;
                }
                let frame = event
                    .data()
                    .as_string()
                    .filter(|data| data.len() <= 2_000_000)
                    .ok_or_else(|| "Invalid room data".to_string())
                    .and_then(|data| decode(&data, arena, mode));
                queue.frames.push_back(frame);
                queue.received = Instant::now();
            });
            // The browser owns the callback until the handler is removed on drop.
            ws.set_onmessage(Some(receive.into_js_value().unchecked_ref()));
            let buffer = inbox.clone();
            let close = Closure::<dyn FnMut(CloseEvent)>::new(move |event: CloseEvent| {
                if !event.reason().is_empty() {
                    buffer.lock().unwrap().frames.push_back(Err(event.reason()));
                }
            });
            ws.set_onclose(Some(close.into_js_value().unchecked_ref()));
        }
        Self { socket, inbox }
    }

    pub fn try_frame(&self) -> Result<Option<Frame>, String> {
        let Some(socket) = &self.socket else {
            return Err("Cannot open this server. Try a secure wss:// address.".into());
        };
        let mut inbox = self.inbox.lock().unwrap();
        if inbox.overflow {
            return Err("Client fell behind. Please rejoin.".into());
        }
        if let Some(frame) = inbox.frames.pop_front() {
            return frame.map(Some);
        }
        if socket.ready_state() == WebSocket::CLOSED {
            return Err("Room closed. Check the server address and available seats.".into());
        }
        if inbox.received.elapsed().as_secs() > 10 {
            return Err("Room timed out.".into());
        }
        Ok(None)
    }

    pub fn submit(&self, input: Input) -> bool {
        self.socket.as_ref().is_some_and(|s| {
            s.ready_state() == WebSocket::OPEN
                && s.buffered_amount() < 64 * 1024
                && serde_json::to_string(&input).is_ok_and(|text| s.send_with_str(&text).is_ok())
        })
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        if let Some(socket) = self.socket.take() {
            socket.set_onmessage(None);
            socket.set_onclose(None);
            let _ = socket.close();
        }
    }
}
