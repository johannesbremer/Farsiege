//! Keep native DNS, TLS and idle reads off the render thread.
use super::{Arena, Frame, Input, Mode, decode};
use std::{
    io::ErrorKind,
    sync::{
        Mutex,
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, Instant},
};
use tungstenite::{
    Error, Message, client::connect_with_config, protocol::WebSocketConfig, stream::MaybeTlsStream,
};

pub struct Link {
    actions: SyncSender<Input>,
    frames: Mutex<Receiver<Result<Frame, String>>>,
}

impl Link {
    pub fn start(base: &str, arena: Arena, mode: Mode, code: &str) -> Self {
        let url = super::room_url(base, arena, mode, code);
        let (actions, inputs) = mpsc::sync_channel(12);
        let (output, frames) = mpsc::sync_channel(50);
        std::thread::spawn(move || {
            if let Err(message) = pump(&url, arena, mode, inputs, &output) {
                let _ = output.try_send(Err(message));
            }
        });
        Self { actions, frames: Mutex::new(frames) }
    }

    pub fn try_frame(&self) -> Result<Option<Frame>, String> {
        match self.frames.lock().unwrap().try_recv() {
            Ok(msg) => msg.map(Some),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err("Connection closed".into()),
        }
    }

    pub fn submit(&self, input: Input) -> bool {
        self.actions.try_send(input).is_ok()
    }
}

fn pump(
    url: &str,
    arena: Arena,
    mode: Mode,
    inputs: Receiver<Input>,
    output: &SyncSender<Result<Frame, String>>,
) -> Result<(), String> {
    let config = WebSocketConfig::default().max_message_size(Some(2_000_000)).max_frame_size(Some(2_000_000));
    let (mut socket, _) = connect_with_config(url, Some(config), 1).map_err(|e| match e {
        Error::Http(res) if res.status().as_u16() == 409 => "Room full. Try another code.".to_string(),
        Error::Http(res) if res.status().as_u16() == 404 => {
            "Room path unavailable. Check the client and server versions.".into()
        }
        _ if url.starts_with("ws://127.0.0.1:8787/") || url.starts_with("ws://localhost:8787/") => {
            "Local server offline. Run npm --prefix worker run dev".into()
        }
        _ => "Could not connect. Check the server address and try again.".into(),
    })?;
    let tcp = match socket.get_mut() {
        MaybeTlsStream::Plain(tcp) => tcp,
        MaybeTlsStream::Rustls(conn) => &mut conn.sock,
        _ => return Err("Unsupported socket transport".into()),
    };
    tcp.set_nonblocking(true).map_err(|e| e.to_string())?;
    let _ = tcp.set_nodelay(true);
    let mut last = Instant::now();
    loop {
        match inputs.recv_timeout(Duration::from_millis(3)) {
            Ok(input) => {
                let json = serde_json::to_string(&input).map_err(|e| e.to_string())?;
                match socket.send(Message::text(json)) {
                    Ok(()) => (),
                    Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => (),
                    Err(e) => return Err(e.to_string()),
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
            Err(e) => return Err(e.to_string()),
        }
        loop {
            match socket.read() {
                Ok(Message::Text(text)) => {
                    let frame = decode(text.as_str(), arena, mode)?;
                    output.try_send(Ok(frame)).map_err(|_| "Client fell behind")?;
                    last = Instant::now();
                }
                Ok(Message::Close(close)) => {
                    return Err(close.map_or_else(|| "Room closed".to_string(), |c| c.reason.to_string()));
                }
                Ok(_) => (),
                Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(e.to_string()),
            }
        }
        if last.elapsed() > Duration::from_secs(8) {
            return Err("Room timed out".into());
        }
    }
}
