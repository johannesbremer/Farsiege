# WebSocket contract

Farsiege compiles [the Rust simulation](../crates/arena/src/lib.rs) into each Bevy client and into [the room Wasm module](../crates/room/src/lib.rs). Both directions use Serde. The Worker routes connections and copies messages into or out of Wasm. It does not maintain separate TypeScript definitions of players, gear or world edits.

A client connects at `/v{version}/{arena}/{mode}/{room}`. The [Worker](../worker/src/index.ts) reads the supported version from the loaded Wasm module. Its HTTP `/health` endpoint reports that number. A version mismatch returns HTTP 409 or closes an upgraded socket with code 4001 and the required version before allocating a seat.

An optional `?bots=off|easy|normal|hard` sets the first connection’s preference. The server groups players by path and reports the active setting as `state.skill`. A vacant player slot has `vacant: true`, `bot: false` and zero HP. Slot IDs stay stable across disconnects.

The ordered `arenas` list pairs each map path with its total seat count. Both `state.seats` and `state.players` use that length. The legacy `seats` value describes the default map.

The [v16 contract](v16.json) contains two standalone JSON Schemas. Use `clientToRoom` to validate an input and `roomToClient` to validate a snapshot. Each has its own schema root for reference resolution. In CI, [the Wasm tests](../worker/test/simulation.test.mjs) use Ajv to validate serialized commands and snapshots through a match and terrain reset in each map and mode. They also check that unknown tools, extra command fields and incorrect vector lengths are rejected. Inputs carry a sequence, key mask, view angles, selected item and optional recipe, team choice or bot order. The server validates reach, inventory, rates and game rules. The authoritative `state.countdown` decreases from 300 to zero at 30 Hz before the first match. During that period `state.tick` stays at zero. A welcome frame assigns a seat and supplies every current terrain change. The welcome `seat` indexes `state.seats` for the lifetime of the connection. Its `player` is null until assigned, then indexes `state.players`. Send an input with `team` set to `Tide`, `Flare` or `Random` to choose. The room ignores other actions in that packet. An unassigned seat with `required` set at arrival (90 ticks or fewer remaining) must choose even after a rematch. Other unassigned seats receive a random team at zero. Following frames carry current player state, events and incremental terrain edits.

## Arrow updates and flow control in v16

Welcome includes every shot. Subsequent frames replace moving shots and TNT, but send each embedded arrow only when it lands. Cache embedded arrows by shot ID, upsert before rendering, and discard IDs listed in `removed_arrows` on expiry or block removal. Clear the cache on welcome or round change. Apply each delta in order even when skipping renders. The server controls expiry. The embedded arrow’s initial fuse is not refreshed.

Send the plain text message `ack` once per decoded frame, including welcome. This transport acknowledgement is separate from JSON game inputs and does not reset the idle timeout. A connection exceeding 60 outstanding frames or 4 MiB of unacknowledged payload closes with code 4003. Rejoin to receive a fresh snapshot.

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
