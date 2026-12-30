//! The browser keeps delivering WebSocket messages while a tab is not drawing.
use super::{Arena, Failure, Frame, Input, Pending, Texts, decode};
use std::sync::{Arc, Mutex};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{CloseEvent, MessageEvent, WebSocket};
use web_time::Instant;

struct Inbox {
    frames: Pending,
    received: Instant,
}

pub struct Link {
    socket: Option<WebSocket>,
    inbox: Arc<Mutex<Inbox>>,
}

impl Link {
    pub fn start(base: &str, arena: Arena, code: &str, skill: rift_arena::BotSkill) -> Self {
        let url = super::room_url(base, arena, code, skill);
        let inbox = Arc::new(Mutex::new(Inbox { frames: Pending::default(), received: Instant::now() }));
        let socket = WebSocket::new(&url).ok();
        if let Some(ws) = &socket {
            ws.set_binary_type(web_sys::BinaryType::Arraybuffer);
            let mut decoder = super::wire::Decoder::default();
            let buffer = inbox.clone();
            let sender = ws.clone();
            let receive = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
                let mut queue = buffer.lock().unwrap();
                if queue.frames.error.is_some() {
                    return;
                }
                let frame = event
                    .data()
                    .dyn_into::<js_sys::ArrayBuffer>()
                    .ok()
                    .filter(|data| data.byte_length() as usize <= super::wire::MAX_BYTES)
                    .ok_or(Failure::Label(Texts::room_data))
                    .and_then(|data| decode(&mut decoder, &js_sys::Uint8Array::new(&data).to_vec(), arena));
                match frame {
                    Ok((frame, reply)) => {
                        if sender.send_with_str(reply).is_err() {
                            queue.frames.error = Some(Failure::Label(Texts::room_closed));
                        } else if let Some(frame) = frame {
                            queue.frames.push(frame);
                        }
                    }
                    Err(error) => queue.frames.error = Some(error),
                }
                queue.received = Instant::now();
            });
            // The browser owns the callback until the handler is removed on drop.
            ws.set_onmessage(Some(receive.into_js_value().unchecked_ref()));
            let buffer = inbox.clone();
            let close = Closure::<dyn FnMut(CloseEvent)>::new(move |event: CloseEvent| {
                if matches!(event.code(), 4001 | 4002) || !event.reason().is_empty() {
                    buffer
                        .lock()
                        .unwrap()
                        .frames
                        .error
                        .get_or_insert_with(|| Failure::closed(event.code(), &event.reason()));
                }
            });
            ws.set_onclose(Some(close.into_js_value().unchecked_ref()));
        }
        Self { socket, inbox }
    }

    pub fn try_frame(&self) -> Result<Option<Frame>, Failure> {
        let Some(socket) = &self.socket else {
            return Err(Failure::Label(Texts::secure_error));
        };
        let mut inbox = self.inbox.lock().unwrap();
        if let Some(frame) = inbox.frames.take()? {
            return Ok(Some(frame));
        }
        if socket.ready_state() == WebSocket::CLOSED {
            return Err(Failure::Label(Texts::closed_seats));
        }
        if inbox.received.elapsed().as_secs() > 10 {
            return Err(Failure::Label(Texts::timeout));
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

pub(super) struct Lookup {
    socket: Option<WebSocket>,
    result: Arc<Mutex<Option<super::Population>>>,
}

impl Lookup {
    pub fn start(url: String) -> Self {
        let result = Arc::new(Mutex::new(None));
        let socket = WebSocket::new(&url).ok();
        if let Some(ws) = &socket {
            let output = result.clone();
            let receive = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
                if let Some(text) = event.data().as_string().filter(|s| s.len() <= 512) {
                    *output.lock().unwrap() = serde_json::from_str(&text).ok();
                }
            });
            ws.set_onmessage(Some(receive.into_js_value().unchecked_ref()));
        }
        Self { socket, result }
    }

    pub fn take(&mut self) -> Option<super::Population> {
        self.result.lock().unwrap().take()
    }
}

impl Drop for Lookup {
    fn drop(&mut self) {
        if let Some(socket) = self.socket.take() {
            socket.set_onmessage(None);
            let _ = socket.close();
        }
    }
}
