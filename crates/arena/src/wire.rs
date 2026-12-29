//! Shared snapshot codec. Inputs remain small text messages.
use super::*;
use lz4_flex::block;

pub const MAX_BYTES: usize = 2_000_000;

// One independent LZ4 block per WebSocket message, prefixed with its decoded length.
pub fn compress(data: &[u8], out: &mut Vec<u8>) {
    assert!(data.len() <= MAX_BYTES);
    out.resize(4 + block::get_maximum_output_size(data.len()), 0);
    out[..4].copy_from_slice(&(data.len() as u32).to_le_bytes());
    let n = block::compress_into(data, &mut out[4..]).expect("maximum LZ4 block capacity");
    out.truncate(4 + n);
}

pub fn inflate(bytes: &[u8], out: &mut Vec<u8>) -> Option<()> {
    let (size, block) = bytes.split_first_chunk::<4>()?;
    let size = u32::from_le_bytes(*size) as usize;
    if size == 0 || size > MAX_BYTES || bytes.len() > MAX_BYTES {
        return None;
    }
    out.resize(size, 0);
    (block::decompress_into(block, out).ok()? == size).then_some(())
}

// Missing means unchanged. An explicit null clears an optional field.
fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

// Float equality conflates signed zeros. Preserve the exact coordinates and angles
// a full JSON snapshot would have delivered, including across zero crossings.
fn vector_bits(value: Vec3) -> [u32; 3] {
    value.to_array().map(f32::to_bits)
}

fn changed<T: PartialEq>(a: T, b: T) -> bool {
    a != b
}

macro_rules! player_fields {
    ($($(#[$attr:meta])* $field:ident: $ty:ty $(=> $key:path)?),* $(,)?) => {
        #[derive(Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        #[cfg_attr(test, derive(schemars::JsonSchema))]
        struct Patch {
            id: usize,
            $(
                $(#[$attr])*
                #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
                $field: Option<$ty>,
            )*
        }

        pub(crate) const PATCH_FIELDS: &[&str] = &[$(stringify!($field)),*];

        impl Patch {
            fn between(old: &Player, new: &Player) -> Option<Self> {
                // Exhaustive so new gameplay fields cannot silently go missing from updates.
                let Player { id, $($field,)* last_hit: _, heal_at: _ } = new;
                let update = Self {
                    id: *id,
                    $($field: changed($($key)?(old.$field), $($key)?(*$field)).then_some(*$field),)*
                };
                ($(update.$field.is_some())||*).then_some(update)
            }

            // A set bit means the field follows, even if its value is None.
            fn write(&self, out: Vec<u8>) -> Vec<u8> {
                let mut bit = 1u64;
                let mut mask = 0u64;
                $(if self.$field.is_some() { mask |= bit; } bit <<= 1;)*
                debug_assert_eq!(bit, 1 << PATCH_FIELDS.len());
                let mut out = postcard::to_extend(&(self.id, mask), out).unwrap();
                $(if let Some(value) = &self.$field {
                    out = postcard::to_extend(value, out).unwrap();
                })*
                out
            }

            fn read(bytes: &mut &[u8]) -> Option<Self> {
                let (id, mut mask): (usize, u64) = take(bytes)?;
                if id >= MAX_SLOTS || mask == 0 { return None; }
                let patch = Self { id, $($field: {
                    let present = mask & 1 != 0;
                    mask >>= 1;
                    if present { Some(take(bytes)?) } else { None }
                },)* };
                (mask == 0).then_some(patch)
            }

            fn apply(self, player: &mut Player) {
                $(if let Some(value) = self.$field { player.$field = value; })*
            }
        }
    };
}

player_fields! {
    custom_name: Option<PlayerName>, bot: bool, vacant: bool,
    #[cfg_attr(test, schemars(with = "Option<[f32; 3]>"))]
    pos: Vec3 => vector_bits,
    #[cfg_attr(test, schemars(with = "Option<[f32; 3]>"))]
    vel: Vec3 => vector_bits,
    yaw: f32 => f32::to_bits, pitch: f32 => f32::to_bits, grounded: bool, sneaking: bool, wet: bool, hp: i16,
    respawn: u16, immunity: u16, dive: u16, cooldown: u16, use_delay: u16,
    draw: u16, item: Item, pack: Pack, bricks: u8, tnt: u8, refill: u16,
    #[cfg_attr(test, schemars(with = "Option<[i32; 3]>"))]
    mining: Option<IVec3>,
    progress: u16, kills: u16, deaths: u16, captures: u16, drain: u16, repairs: u16,
    death: Option<Death>, assignment: Option<(TeamOrder, usize, u32)>,
    ack: u32, coyote: u8, knock: u8,
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Packet {
    seq: u32,
    base: Option<u32>,
    changes: Vec<Patch>,
    frame: Frame,
}

fn take<'a, T: Deserialize<'a>>(bytes: &mut &'a [u8]) -> Option<T> {
    let (value, rest) = postcard::take_from_bytes(bytes).ok()?;
    *bytes = rest;
    Some(value)
}

impl Packet {
    pub fn write(&self, out: &mut Vec<u8>) {
        out.clear();
        let mut bytes =
            postcard::to_extend(&(self.seq, self.base, &self.frame, self.changes.len()), std::mem::take(out))
                .unwrap();
        for patch in &self.changes {
            bytes = patch.write(bytes);
        }
        *out = bytes;
    }

    pub fn read(mut bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_BYTES {
            return None;
        }
        let (seq, base, frame, count): (u32, Option<u32>, Frame, usize) = take(&mut bytes)?;
        if count > MAX_SLOTS {
            return None;
        }
        let mut changes = Vec::with_capacity(count);
        for _ in 0..count {
            changes.push(Patch::read(&mut bytes)?);
        }
        bytes.is_empty().then_some(Self { seq, base, frame, changes })
    }
}

pub(crate) const MOTION_TICKS: u32 = HZ / 5;
pub(crate) const MAX_ERROR: f32 = 0.1;

// Advance the patch baseline identically on both ends. Crossing a six-tick
// boundary always diffs against exact motion, even after a delayed broadcast.
fn projection_time(previous: u32, state: &State) -> Option<f32> {
    (state.countdown == 0
        && state.ended.is_none()
        && state.tick > previous
        && state.tick / MOTION_TICKS == previous / MOTION_TICKS)
        .then(|| (state.tick - previous) as f32 * DT)
}

fn moving_bot(p: &Player) -> bool {
    p.bot && !p.vacant && p.alive()
}

fn project(p: &mut Player, state: &State, dt: Option<f32>) -> bool {
    if let Some(dt) = dt
        && moving_bot(p)
        && !state.carrying(p.id)
    {
        p.pos += p.vel * dt;
        return true;
    }
    false
}

#[derive(Default)]
pub struct Encoder {
    seq: u32,
    round: u32,
    tick: u32,
    players: Vec<Player>,
}

impl Encoder {
    pub fn packet(&mut self, mut frame: Frame) -> Packet {
        if frame.seat.is_some() {
            // A private welcome may be between ticks. Force a common baseline on the
            // next broadcast, without advancing the sequence for existing peers.
            self.players.clear();
            return Packet { seq: self.seq, base: None, changes: vec![], frame };
        }
        let previous = self.seq;
        self.seq = previous.wrapping_add(1);
        let state = &mut frame.state;
        // Ordered delivery and explicit gap recovery make periodic roster retransmits unnecessary.
        let refresh = self.round != state.round || self.players.len() != state.players.len();
        self.round = state.round;
        let mut changes = vec![];
        if refresh {
            self.players.clone_from(&state.players);
        } else {
            let dt = projection_time(self.tick, state);
            let mut players = std::mem::take(&mut state.players);
            for (old, new) in self.players.iter_mut().zip(&mut players) {
                if project(old, state, dt)
                    && moving_bot(new)
                    && old.pos.distance_squared(new.pos) <= MAX_ERROR * MAX_ERROR
                {
                    // Only the outgoing copy is approximate. Keep aim and combat exact.
                    new.pos = old.pos;
                    new.vel = old.vel;
                }
                changes.extend(Patch::between(old, new));
            }
            self.players = players;
        }
        self.tick = state.tick;
        Packet { seq: self.seq, base: (!refresh).then_some(previous), changes, frame }
    }
}

#[derive(Default)]
pub struct Decoder {
    seq: Option<u32>,
    round: u32,
    tick: u32,
    players: Vec<Player>,
    waiting: bool,
    scratch: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    Invalid,
    Resync,
    Waiting,
}

impl Decoder {
    pub fn decode(&mut self, bytes: &[u8]) -> Result<Frame, DecodeError> {
        inflate(bytes, &mut self.scratch).ok_or(DecodeError::Invalid)?;
        self.apply(Packet::read(&self.scratch).ok_or(DecodeError::Invalid)?)
    }

    pub fn apply(&mut self, packet: Packet) -> Result<Frame, DecodeError> {
        use DecodeError::*;
        let Packet { seq, base, changes, mut frame } = packet;
        let welcome = frame.seat.is_some();
        let state = &mut frame.state;
        if !welcome {
            if self.waiting {
                return Err(Waiting);
            }
            // Even a full roster cannot restore lost terrain and embedded arrow edits.
            if self.seq.is_none_or(|n| n.wrapping_add(1) != seq)
                || base.is_some_and(|n| Some(n) != self.seq || state.round != self.round)
            {
                self.waiting = true;
                return Err(Resync);
            }
        }
        if base.is_some() {
            // Validate the entire patch list before projecting or mutating the shared baseline.
            if welcome
                || !state.players.is_empty()
                || changes.len() > self.players.len()
                || changes.last().is_some_and(|change| change.id >= self.players.len())
                || changes.windows(2).any(|pair| pair[0].id >= pair[1].id)
            {
                return Err(Invalid);
            }
            let dt = projection_time(self.tick, state);
            for player in &mut self.players {
                project(player, state, dt);
            }
            for change in changes {
                let id = change.id;
                change.apply(&mut self.players[id]);
            }
            state.players.clone_from(&self.players);
        } else {
            if !changes.is_empty() || state.players.len() != state.arena.slots() {
                return Err(Invalid);
            }
            self.players.clone_from(&state.players);
        }
        self.round = state.round;
        self.tick = state.tick;
        self.seq = Some(seq);
        self.waiting = false;
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn receive(decoder: &mut Decoder, packet: Packet) -> Frame {
        let mut raw = Vec::new();
        let mut bytes = Vec::new();
        packet.write(&mut raw);
        compress(&raw, &mut bytes);
        decoder.decode(&bytes).unwrap()
    }

    #[test]
    fn bot_motion_is_bounded_and_refreshes_on_tick_boundaries() {
        let mut game = Game::new(Mode::Flag);
        let mut tx = Encoder::default();
        let mut rx = Decoder::default();
        game.state.countdown = 0;
        let p = &mut game.state.players[0];
        p.bot = true;
        p.vacant = false;
        p.pos = Vec3::ZERO;
        p.vel = Vec3::X * 3.;
        receive(&mut rx, tx.packet(game.welcome(0)));
        receive(&mut rx, tx.packet(game.frame()));

        game.state.tick = 2;
        let p = &mut game.state.players[0];
        p.pos.x = 0.25;
        p.vel.x = 4.;
        p.hp = 75;
        p.yaw = 1.;
        let packet = tx.packet(game.frame());
        assert!(packet.changes[0].pos.is_none() && packet.changes[0].vel.is_none());
        let frame = receive(&mut rx, packet);
        let p = &frame.state.players[0];
        assert!((p.pos.x - 0.2).abs() < 1e-6);
        assert_eq!((p.vel.x, p.hp, p.yaw), (3., 75, 1.));

        // A sudden stop needs an early correction even with unchanged real position.
        game.state.tick = 4;
        game.state.players[0].vel = Vec3::ZERO;
        let frame = receive(&mut rx, tx.packet(game.frame()));
        assert_eq!(frame.state.players[0].pos.x, 0.25);
        assert_eq!(frame.state.players[0].vel, Vec3::ZERO);

        // Skip over the refresh tick, then check exact motion on role changes.
        for tick in [7, 8, 9, 10, 11] {
            game.state.tick = tick;
            game.state.players[0].pos.x += 0.01;
            game.state.flags[0] = if tick == 8 { Flag::Held(0) } else { Flag::Home };
            game.state.players[0].hp = if tick == 9 { 0 } else { 75 };
            game.state.players[0].bot = tick != 11;
            let frame = receive(&mut rx, tx.packet(game.frame()));
            assert_eq!(frame.state.players[0].pos, game.state.players[0].pos);
        }
    }

    #[test]
    fn changes_preserve_signed_zero_and_clear_nullable_fields() {
        let mut game = Game::new(Mode::Flag);
        let mut tx = Encoder::default();
        let mut rx = Decoder::default();
        receive(&mut rx, tx.packet(game.welcome(0)));
        let p = &mut game.state.players[0];
        p.pitch = 0.;
        p.mining = Some(IVec3::X);
        p.custom_name = PlayerName::parse("test");
        receive(&mut rx, tx.packet(game.frame()));
        let p = &mut game.state.players[0];
        p.pitch = -0.;
        p.mining = None;
        p.custom_name = None;
        let delta = tx.packet(game.frame());
        assert_eq!(delta.changes.len(), 1);
        let result = receive(&mut rx, delta);
        let p = &result.state.players[0];
        assert_eq!(p.pitch.to_bits(), (-0.0f32).to_bits());
        assert_eq!(p.mining, None);
        assert_eq!(p.custom_name, None);
        for _ in 0..HZ {
            let packet = tx.packet(game.frame());
            assert!(packet.base.is_some());
            assert!(packet.changes.is_empty());
            receive(&mut rx, packet);
        }
    }

    #[test]
    fn late_join_gap_and_rematch_keep_one_broadcast_sequence() {
        let mut game = Game::new(Mode::Flag);
        let mut tx = Encoder::default();
        let mut a = Decoder::default();
        let mut b = Decoder::default();
        receive(&mut a, tx.packet(game.welcome(0)));
        receive(&mut a, tx.packet(game.frame()));
        game.state.players[0].hp = 77;
        receive(&mut b, tx.packet(game.welcome(1)));
        game.state.players[0].hp = 100;
        let refresh = tx.packet(game.frame());
        assert!(refresh.base.is_none());
        let json = serde_json::to_vec(&refresh).unwrap();
        for rx in [&mut a, &mut b] {
            let frame = receive(rx, serde_json::from_slice(&json).unwrap());
            assert_eq!(frame.state.players[0].hp, 100);
        }
        // Lose one terrain edit. A roster refresh alone must not unblock the receiver.
        game.terrain.set(IVec3::new(0, 27, 0), Block::Tide);
        tx.packet(game.frame());
        assert_eq!(a.apply(tx.packet(game.frame())).unwrap_err(), DecodeError::Resync);
        for _ in 0..HZ {
            assert_eq!(a.apply(tx.packet(game.frame())).unwrap_err(), DecodeError::Waiting);
        }
        let restored = receive(&mut a, tx.packet(game.welcome(0)));
        assert_eq!(restored.edits, game.terrain.patch());
        assert!(!restored.edits.is_empty());
        receive(&mut a, tx.packet(game.frame()));
        game.restart();
        let next = tx.packet(game.frame());
        assert!(next.base.is_none());
        assert_eq!(receive(&mut a, next).state.round, 2);
    }

    #[test]
    fn invalid_delta_leaves_the_previous_baseline_intact() {
        let mut game = Game::new(Mode::Flag);
        let mut tx = Encoder::default();
        let mut rx = Decoder::default();
        receive(&mut rx, tx.packet(game.welcome(0)));
        let original = receive(&mut rx, tx.packet(game.frame()));
        game.state.players[0].hp = 42;
        game.state.players[1].hp = 43;
        let mut delta = tx.packet(game.frame());
        delta.changes[1].id = 0;
        assert!(matches!(rx.apply(delta), Err(DecodeError::Invalid)));
        assert_eq!(rx.players[0].hp, original.state.players[0].hp);
    }

    #[test]
    fn reject_invalid_binary_changes() {
        let game = Game::new(Mode::Flag);
        let mut frame = game.welcome(0);
        frame.seat = None;
        frame.state.players.clear();
        let header = postcard::to_allocvec(&(2u32, Some(1u32), &frame, 1usize)).unwrap();
        for change in [(0usize, 0u64), (0, 1 << PATCH_FIELDS.len()), (MAX_SLOTS, 1)] {
            let bytes = postcard::to_extend(&change, header.clone()).unwrap();
            assert!(Packet::read(&bytes).is_none());
        }
        let bytes = postcard::to_allocvec(&(2u32, Some(1u32), &frame, MAX_SLOTS + 1)).unwrap();
        assert!(Packet::read(&bytes).is_none());
    }

    #[test]
    fn reject_corrupt_or_oversized_streams() {
        let mut bytes = Vec::new();
        let mut scratch = Vec::new();
        compress(b"snapshot", &mut bytes);
        bytes.pop();
        assert!(inflate(&bytes, &mut scratch).is_none());
        assert!(inflate(&u32::MAX.to_le_bytes(), &mut scratch).is_none());
        assert!(scratch.capacity() < MAX_BYTES);
        let game = Game::new(Mode::Flag);
        Encoder::default().packet(game.welcome(0)).write(&mut bytes);
        assert!(Packet::read(&bytes[..bytes.len() - 1]).is_none());
        bytes.push(0);
        assert!(Packet::read(&bytes).is_none());
    }
}
