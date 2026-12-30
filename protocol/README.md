# WebSocket contract

Farsiege compiles [the Rust simulation](../crates/arena/src/lib.rs) into each Bevy client and into [the room Wasm module](../crates/room/src/lib.rs). Both directions use Serde. The Worker routes connections and copies messages into or out of Wasm. It does not maintain separate TypeScript definitions of players, gear or world edits.

A client connects at `/v{version}/{arena}/flag/{room}`. The [Worker](../worker/src/index.ts) reads the supported version from the loaded Wasm module. Its HTTP `/health` endpoint reports that number. A version mismatch returns HTTP 409. For an upgraded socket, the Worker reports its version and closes with 4001 for an older client or 4002 for a newer client before allocating a seat.

An optional `?bots=off|easy|normal|hard` sets the first connection’s preference. The server groups players by path and reports the active setting as `state.skill`. A vacant player slot has `vacant: true`, `bot: false` and zero HP. Slot IDs stay stable across disconnects.

The ordered `arenas` list pairs each map path with its total seat count. Both `state.seats` and the reconstructed `state.players` use that length. The legacy `seats` value describes the default map.

The [v20 contract](v20.json) contains two standalone JSON Schemas. Use `clientToRoom` to validate an input and `roomToClient` to validate a decoded packet projected to JSON. Field paths below are relative to its `frame` unless noted. Each has its own schema root for reference resolution. In CI, [the Wasm tests](../worker/test/simulation.test.mjs) use Ajv to validate serialized commands and snapshots through a match and terrain reset on the classic maps. They also check that unknown tools, extra command fields and incorrect vector lengths are rejected. Inputs carry a sequence, key mask, view angles, selected item and optional recipe, team choice or bot order. The server validates reach, inventory, rates and game rules. The authoritative `state.countdown` decreases from 300 to zero at 30 Hz before the first match. During that period `state.tick` stays at zero. A welcome frame assigns a seat and supplies every current terrain change. The welcome `seat` indexes `state.seats` for the lifetime of the connection. Its `player` is null until assigned, then indexes `state.players`. Send an input with `team` set to `Tide`, `Flare` or `Random` to choose. The room ignores other actions in that packet. An unassigned seat with `required` set at arrival (90 ticks or fewer remaining) must choose even after a rematch. Other unassigned seats receive a random team at zero. Following frames carry current player state, events and incremental terrain edits.

## Multiple flags in v20

`state.flags` alternates Tide and Flare for each objective in letter order. Highlands has four entries (two per team), Summit has six (three per team) and the other maps have two. Each player can carry one flag. Any enemy flag scores at the central home stand. All eight arenas have new terrain, so clients and rooms must upgrade together.

On Breakwater, `state.cannons` contains 60 fixed guns across two decks of two stationary ships. Sea level is 3.5 blocks and kills on contact. Bucket water above the sea works normally. Each land map has four guns in mirrored pairs. Sunvault, Crags and Fjord have a low pair followed by an elevated pair. The other land maps have two elevated pairs. All use the operator’s TNT.

## Lobby in v19

A WebSocket at `/v20/lobby/{room}` receives one JSON array in arena order, then closes. Each entry is null for an empty room or a pair of the active bot setting and connected seat count. Reading it never joins a match. During the countdown, a seat with no assigned player or with `random` set displays Random. Otherwise its player slot identifies the chosen team.

## Capture the Flag in v18

Rooms run Capture the Flag exclusively. The state no longer carries a mode or reactor holes. Player records and patches omit drain and repair counters. Seal blocks and breach and seal events are gone. This changes binary enum indices and patch bits, so clients and rooms must upgrade together.

## Timing and room lifetime

The [client](../crates/client/src/session.rs) polls the network once per Bevy update, then consumes elapsed time in 30 Hz steps using the simulation’s shared `DT`. This lets it process incoming frames even when no movement step is due. It caps the time added per frame at 125 ms and consumes one-shot inputs on the first step. Keep a single accumulator if moving this logic to [Bevy’s fixed clock](https://docs.rs/bevy/0.18.1/bevy/time/struct.Time.html).

Each connected room runs a timer and keeps its Wasm simulation in memory. The last disconnect cancels the timer, and the next join starts a fresh match. A scheduled timer prevents [Durable Object hibernation](https://developers.cloudflare.com/durable-objects/concepts/durable-object-lifecycle/). If a future lobby keeps sockets open without ticking, consider [hibernatable WebSockets](https://developers.cloudflare.com/durable-objects/best-practices/websockets/) and plan how to restore seats and room state after wake-up.

## Compressed snapshots in v17

Send commands as JSON text of at most 256 UTF-8 bytes. The Worker [encodes directly into Wasm memory](https://developer.mozilla.org/en-US/docs/Web/API/TextEncoder/encodeInto) and rejects incomplete writes before calling Rust. [Serde rejects unknown input fields](https://serde.rs/container-attrs.html#deny_unknown_fields). Room messages are binary WebSocket messages, each containing a four-byte little-endian decoded length followed by one independent LZ4 block. Both compressed and inflated messages are limited to 2,000,000 bytes. The room encodes each broadcast once for all sockets. The Worker disables WebSocket compression to avoid compressing the same payload again.

The [Rust codec](../crates/arena/src/wire.rs) writes a Postcard tuple of `(seq, base, frame, change_count)` followed by that many patches. Full player records include all three nullable fields even when empty. Each patch starts with a Postcard slot ID and a variable-length unsigned 64-bit bitmask. Bit zero denotes the first field in `patchBits`. Serialize only set fields, in ascending bit order, including their inner option tags where applicable. A missing bit leaves the field alone. Unknown bits, out-of-range slots, empty patches and trailing bytes are invalid. The field order of structs and enum variants is part of the binary contract. The Node tests use a separate Wasm build of the parser and independently reconstruct the roster in JavaScript.

The logical envelope contains `seq`, `base`, `changes` and `frame`. Broadcast sequence numbers increment modulo 2³² even during countdown. A private welcome uses the current sequence without advancing it.

- When `base` is null, replace the whole roster from `frame.state.players`. The room does this on welcome and on the first broadcast after a welcome or round change. Ordered delivery and explicit recovery avoid periodic retransmission of unchanged players.
- Otherwise `base` identifies the preceding broadcast, `frame.state.players` is empty and `changes` contains updates ordered by unique slot ID. Replace only the named fields, including any explicit nulls. Objects like `pack` replace the whole field. Apply updates before discarding superseded render frames.
- If a broadcast sequence or baseline is missing, send `resync` in place of its `ack`. Acknowledge and discard queued broadcasts until the same seat receives a new welcome. Only that welcome can restore missed terrain and embedded arrow changes. Requesting another resync within two seconds closes the connection with code 1008.

### Bot motion

The server runs all AI, movement and combat. Only living, occupied bot slots can use predicted motion. The room and client both advance the previous decoded roster **before** computing or applying patches. Use the incoming flags to exclude flag carriers. Skip prediction on full rosters, during countdown, after match end, when the tick has not advanced, or when the integer quotient of tick divided by six changes.

For each eligible slot, advance position by previous velocity times elapsed ticks times the tick duration. Use 32-bit floats, multiplying the tick count by the duration first. Apply patches to this projected roster and cache the result, including when skipping a render. If the server measures more than 0.1 blocks of error, or the slot dies or changes to a human, it diffs exact motion against the projected baseline immediately. Otherwise it may retain the prior velocity. All other fields, including aim and damage, update normally. At the usual 15 broadcasts per second, clients get exact motion every third broadcast (5 Hz) or sooner.

## Arrow updates and flow control

Welcome includes every shot. Subsequent frames replace moving shots and TNT, but send each embedded arrow only when it lands. Cache embedded arrows by shot ID, upsert before rendering, and discard IDs listed in `removed_arrows` on expiry or block removal. Clear the cache on welcome or round change. Apply each delta in order even when skipping renders. The server controls expiry. The embedded arrow’s initial fuse is not refreshed.

Send the plain text message `ack` once per decoded frame, including welcome, except when requesting resync. This transport acknowledgement is separate from JSON game inputs and does not reset the idle timeout. A connection exceeding 60 outstanding frames or 4 MiB of unacknowledged compressed payload closes with code 4003. Rejoin to receive a fresh snapshot.

## Measuring snapshot traffic

Run `cargo test --locked --release -p rift-room traffic -- --ignored --nocapture --test-threads=1` with other workloads idle. The benchmark uses one connected player turning at 30 Hz, a 10-second countdown and 30 seconds of Flag play. It measures the same frames as full JSON, Postcard before compression and v18 compressed payloads at 15 Hz. Welcome is reported separately. Payloads exclude WebSocket framing and TLS. Input estimates include one three-byte acknowledgement per broadcast.

The benchmark reports mean and p95 elapsed microseconds per snapshot on a single native thread. Add v18 write and compression for room cost, and inflation and read/apply for each client. Simulation, socket I/O and correctness assertions are excluded. It checks every reconstructed frame against the full frame, allowing only bounded bot position error and held velocity between refreshes. Run `cargo test --locked -p farsiege --lib client_replay -- --ignored --nocapture --test-threads=1` for burst delivery.

### Bot prediction benchmark

Run `cargo test --locked --release -p rift-room bot_prediction -- --ignored --nocapture`. The client joins after ten seconds of Flag play, then receives 30 seconds of compressed broadcasts with one human turning in place. The test compares decoded positions to the live server and checks exact motion on refresh ticks, humans, dead players and carriers. Reported errors include early corrections on intermediate snapshots and exclude rendering and network delay.

### Comparing codecs

Run `cargo test --locked --release -p rift-room codec_matrix -- --ignored --nocapture --test-threads=1`. Run this test in isolation because its allocation counter is process-wide. The benchmark replays identical frames through full JSON, zlib-compressed JSON patches, plain binary patches, and binary patches with zlib or LZ4. Selective variants compress at 1,536 bytes and account for a one-byte selector. The full JSON reference now includes explicit nulls on players, so use a separate build of v16 for historical full-frame byte counts.

Each variant reports payload bytes per second, combined allocations and reallocations per snapshot, and mean and p95 timings for each end. The test compares every decoded delta to the JSON patch reference. Only Postcard with LZ4 ships in the live codec. The room reuses serialization and compression buffers, and each client reuses its decompression buffer.

## Item actions in v15

The action bit (128) operates the selected item. It replaces the attack and use bits. Players no longer carry shields, and the Parry and Shatter events have been removed.

## Player names in v14

Send an input with `name` after welcome or during play. Use 1–16 ASCII letters, digits, underscores or hyphens. The room processes only the name in this packet and increments the seat’s `name_revision`. Names are unique within the room, ignoring ASCII case. Enabled bot slots reserve their labels. A conflict sets `name_taken` and leaves the previous name intact. Unassigned seats with a conflict must retry before joining a team. Success clears the flag and updates the seat’s `name` and the assigned player’s `custom_name`. A reservation lasts until the seat changes its name or disconnects. Unnamed players use the existing numbered labels.

## Small-map cannons in v13

Sunvault and Breakwater now have inward-facing cannons on the teams’ bridgeheads. The terrain checksums changed for both modes, so rooms and clients must upgrade together.

## Water surfaces in v12

Terrain edits carry a third field for water flow. It is null for ordinary blocks and map water, `"Source"` for a placed source, or `{"Stream": n}` for horizontal distance since the source or last drop (0–7). A falling column has distance zero. Apply changes to this field even when the block stays water.

## Forward platforms in v11

Both towers extend one block farther toward their targets, with a short walkway back to the deck. Use matching room and client builds for the updated terrain.

## Cannon towers in v10

All eight arenas move their fixed cannons onto small towers at the front edge. The starting terrain checksums changed, so clients and rooms must upgrade together.

## Bot orders and combat feedback in v9

Send `order` as `Defend`, `Escort`, `Bridge` or `Push` on a fresh input sequence. Orders are one-shot requests. A responding bot carries `assignment` as an array of the order, requesting player index and expiration tick. The room chooses a living teammate and ignores orders during the countdown.

Player fields `drain` and `repairs` count enemy core charge lost through that player's breaches and friendly vent patches. They survive respawns and reset between rounds. During respawn, `death` contains the final cause and optional killer index and weapon. A credited knockback into the void can therefore show both the weapon and the fall.

The three largest flag maps have new cover near their stands. Ship matching room and client builds.

## Where TypeScript meets Rust

The Worker uses [generated TypeScript declarations](../worker/src/engine.d.ts) for the actual Wasm exports. When changing a Rust entry point, run `scripts/room-bindings.sh` with the [pinned wasm-bindgen CLI](../docs/releases.md#web) on your path. CI regenerates those declarations from the compiled room, compares them byte for byte and runs TypeScript against them. The generated JavaScript is unused, so every Durable Object can retain its own isolated Wasm instance.

## Changing the protocol

1. Edit the shared types, key bindings or map generation. Run `cargo test --locked -p rift-arena --lib published_protocol`.
2. If the contract changes, increment `PROTOCOL_VERSION` in the arena crate. Generate a new version with `RIFTWARD_UPDATE_SCHEMA=1 cargo test --locked -p rift-arena --lib published_protocol`. Commit the new file and preserve all previous files.
3. Review the schema change and run the [integration tests](../README.md#development). Distribute matched builds of the room and clients. A Worker serves one protocol version at a time.

[The test](../crates/arena/src/contract.rs) uses [Schemars](https://docs.rs/schemars/) in test builds only. Both peers generate their own starting arena, so the snapshot includes CRC32 regression checks for all eight base maps. It also covers seats, tick rate and key bits. Changes to movement prediction, timing or the meaning of an existing field can still require a manual version bump. Schema equality alone cannot prove identical behavior.
