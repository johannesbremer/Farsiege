//! Keep native DNS, TLS and idle reads off the render thread.
use super::{Arena, Failure, Frame, Input, Pending, Texts, decode};
use std::{
    io::ErrorKind,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, Instant},
};
use tungstenite::{
    Error, Message, client::connect_with_config, protocol::WebSocketConfig, stream::MaybeTlsStream,
};

pub struct Link {
    actions: SyncSender<Input>,
    frames: Arc<Mutex<Pending>>,
}

impl Link {
    pub fn start(base: &str, arena: Arena, code: &str, skill: rift_arena::BotSkill) -> Self {
        let url = super::room_url(base, arena, code, skill);
        let (actions, inputs) = mpsc::sync_channel(12);
        let frames = Arc::new(Mutex::new(Pending::default()));
        let output = frames.clone();
        std::thread::spawn(move || {
            if let Err(message) = pump(&url, arena, inputs, &output) {
                output.lock().unwrap().error = Some(message);
            }
        });
        Self { actions, frames }
    }

    pub fn try_frame(&self) -> Result<Option<Frame>, Failure> {
        self.frames.lock().unwrap().take()
    }

    pub fn submit(&self, input: Input) -> bool {
        self.actions.try_send(input).is_ok()
    }
}

fn pump(url: &str, arena: Arena, inputs: Receiver<Input>, output: &Mutex<Pending>) -> Result<(), Failure> {
    let config = WebSocketConfig::default()
        .max_message_size(Some(super::wire::MAX_BYTES))
        .max_frame_size(Some(super::wire::MAX_BYTES));
    let (mut socket, _) = connect_with_config(url, Some(config), 1).map_err(|e| match e {
        Error::Http(res) if res.status().as_u16() == 409 => Failure::Label(Texts::room_full),
        Error::Http(res) if res.status().as_u16() == 404 => Failure::Label(Texts::path_error),
        _ if url.starts_with("ws://127.0.0.1:8787/") || url.starts_with("ws://localhost:8787/") => {
            Failure::Label(Texts::local_offline)
        }
        _ => Failure::Label(Texts::connect_error),
    })?;
    let tcp = match socket.get_mut() {
        MaybeTlsStream::Plain(tcp) => tcp,
        MaybeTlsStream::Rustls(conn) => &mut conn.sock,
        _ => return Err(Failure::Label(Texts::transport_error)),
    };
    tcp.set_nonblocking(true).map_err(|e| Failure::Detail(e.to_string()))?;
    let _ = tcp.set_nodelay(true);
    let mut decoder = super::wire::Decoder::default();
    let mut last = Instant::now();
    loop {
        match inputs.recv_timeout(Duration::from_millis(3)) {
            Ok(input) => {
                let json = serde_json::to_string(&input).map_err(|e| Failure::Detail(e.to_string()))?;
                match socket.send(Message::text(json)) {
                    Ok(()) => (),
                    Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => (),
                    Err(e) => return Err(Failure::Detail(e.to_string())),
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                let _ = socket.close(None);
                return Ok(());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => (),
        }
        match socket.flush() {
            Ok(()) => (),
            Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => (),
            Err(e) => return Err(Failure::Detail(e.to_string())),
        }
        loop {
            match socket.read() {
                Ok(Message::Text(_)) => return Err(Failure::Label(Texts::room_data)),
                Ok(Message::Binary(bytes)) => {
                    let (frame, reply) = decode(&mut decoder, &bytes, arena)?;
                    // Tungstenite retains a partially flushed message on WouldBlock.
                    match socket.send(Message::text(reply)) {
                        Ok(()) => (),
                        Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => (),
                        Err(e) => return Err(Failure::Detail(e.to_string())),
                    }
                    if let Some(frame) = frame {
                        output.lock().unwrap().push(frame);
                        last = Instant::now();
                    }
                }
                Ok(Message::Close(close)) => {
                    return Err(close.map_or_else(
                        || Failure::Label(Texts::room_closed),
                        |c| Failure::closed(c.code.into(), &c.reason),
                    ));
                }
                Ok(_) => (),
                Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(Failure::Detail(e.to_string())),
            }
        }
        if last.elapsed() > Duration::from_secs(8) {
            return Err(Failure::Label(Texts::timeout));
        }
    }
}

pub(super) struct Lookup(Mutex<Receiver<super::Population>>);

impl Lookup {
    pub fn start(url: String) -> Self {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let config = WebSocketConfig::default().max_message_size(Some(512)).max_frame_size(Some(512));
            let Ok((mut socket, _)) = connect_with_config(url.as_str(), Some(config), 0) else { return };
            let tcp = match socket.get_mut() {
                MaybeTlsStream::Plain(tcp) => tcp,
                MaybeTlsStream::Rustls(conn) => &mut conn.sock,
                _ => return,
            };
            if tcp.set_read_timeout(Some(Duration::from_secs(6))).is_ok()
                && let Ok(Message::Text(data)) = socket.read()
                && let Ok(rooms) = serde_json::from_str(&data)
            {
                let _ = sender.send(rooms);
            }
            let _ = socket.close(None);
        });
        Self(Mutex::new(receiver))
    }

    pub fn take(&mut self) -> Option<super::Population> {
        self.0.get_mut().unwrap().try_recv().ok()
    }
}
