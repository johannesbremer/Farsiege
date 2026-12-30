import { snapshots } from "../../scripts/snapshots.mjs";
// Exercise the shipped Wasm module without a wall clock or network. A human seat
// stays connected while seven bots play through a round and a terrain reset.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import Ajv2020 from "ajv/dist/2020.js";

const module = new WebAssembly.Module(readFileSync(new URL("../src/arena.wasm", import.meta.url)));
const encoder = new TextEncoder();
const decoders = new WeakMap();
const version = new WebAssembly.Instance(module).exports.protocol();
const spec = JSON.parse(readFileSync(new URL(`../../protocol/v${version}.json`, import.meta.url), "utf8"));
// Schemars' numeric format tags are annotations. Bounds and tuple sizes are
// expressed as JSON Schema constraints and enforced on every message below.
const ajv = new Ajv2020({ validateFormats: false });
const isCommand = ajv.compile(spec.clientToRoom);
const isFrame = ajv.compile(spec.roomToClient);

function send(room, id, command) {
  const json = JSON.stringify(command);
  assert.ok(isCommand(JSON.parse(json)), ajv.errorsText(isCommand.errors));
  const bytes = encoder.encode(json);
  assert.ok(bytes.length <= room.input_capacity());
  new Uint8Array(room.memory.buffer, room.input_ptr(), bytes.length).set(bytes);
  assert.equal(room.command(id, bytes.length), 1);
}

function snapshot(room, ptr) {
  assert.notEqual(ptr, 0);
  const bytes = new Uint8Array(room.memory.buffer, ptr, room.output_len());
  if (!decoders.has(room)) {
    decoders.set(room, snapshots(packet => assert.ok(isFrame(packet), ajv.errorsText(isFrame.errors))));
  }
  return decoders.get(room)(bytes);
}

test("contract rejects unknown tools, extra command fields and malformed positions", () => {
  const base = { seq: 1, keys: 0, yaw: 0, pitch: 0, item: "Blade" };
  assert.equal(spec.version, version);
  assert.equal(isCommand({ ...base, item: "Unknown" }), false);
  assert.equal(isCommand({ ...base, seat: 5 }), false);
  const room = new WebAssembly.Instance(module).exports;
  assert.equal(room.init(0), spec.tickRate);
  const welcome = snapshot(room, room.welcome(room.join()));
  assert.equal(welcome.state.players.length, spec.seats);
  welcome.state.players[0].pos.pop();
  assert.equal(isFrame({ frame: welcome, seq: 0, base: null, changes: [] }), false);
});

test("Wasm: climb an eight-step bridge and land a water-assisted hit on a rival", () => {
  const room = new WebAssembly.Instance(module).exports;
  assert.equal(room.init(0), 30); // Sunvault, Capture the Flag
  // Fill the six other seats with idle players. No position or inventory edits.
  for (let id = 0; id < 8; id++) {
    assert.equal(room.join(), id);
    send(room, id, { seq: 0, keys: 0, yaw: 0, pitch: 0, item: "Blade", team: id % 2 ? "Flare" : "Tide" });
  }
  for (let t = 0; t < 300; t += 4) snapshot(room, room.advance(4));
  const { forward, sprint, sneak, action } = spec.keys;
  const cmd = (keys = 0, yaw = 0, item = "Blade", pitch = 0, craft) => ({ keys, yaw, pitch, item, craft });
  let seq = 0;
  const play = (ticks, a, b) => {
    let frame;
    for (let t = 0; t < ticks; t += 2) {
      seq++;
      for (const [id, input] of [a, b].entries()) {
        if (!input) continue;
        send(room, id, { seq, ...input, craft: t === 0 ? input.craft : undefined });
      }
      frame = snapshot(room, room.advance(2));
    }
    return frame;
  };
  // Line up with the center deck, run out of spawn and meet near midfield.
  play(22, cmd(forward, Math.PI / 2), cmd(forward, -Math.PI / 2));
  play(4, cmd(), cmd());
  const west = cmd(forward | sprint | action, Math.PI, "Brick", -0.5);
  play(68, cmd(forward | sprint), west);
  play(4, cmd(), west);
  const build = forward | sneak | action;
  play(74, cmd(build, 0, "Stair", -0.82, "Stairs"), west);
  const top = play(36, cmd(build, 0, "Stair", -0.82), cmd()).state.players[0];
  assert.equal(top.pos[1], 17);
  assert.equal(top.pack.stairs, 0);
  play(82, cmd(build, 0, "Brick", -0.82));
  play(16, cmd(forward, 0, "Bucket", -1.56));
  const fall = play(16, cmd(0, 0, "Bucket", -1.56)).state.players[0];
  assert.ok(fall.pos[1] > 9 && fall.pos[1] < 10 && fall.vel[1] < -15);
  const landing = play(2, cmd(action, 0, "Bucket", -1.56));
  assert.ok(landing.events.some((e) => e.actor === 0 && e.kind === "Save"));
  assert.equal(landing.state.players[0].hp, 100);
  play(10, cmd(0, 0, "Blade", -0.2));
  const hit = play(2, cmd(action, 0, "Blade", -0.2));
  assert.ok(hit.events.some((e) => e.actor === 0 && e.target === 1 && e.kind.DiveHit === 37));
  assert.equal(hit.state.players[0].dive, 0);
  assert.equal(hit.state.players[1].hp, 63);
});

for (const arena of ["sunvault", "breakwater"]) {
  test(`Wasm: ${arena} completes a full round and resets`, () => {
    const room = new WebAssembly.Instance(module).exports;
    const hz = room.init(Number(arena === "breakwater"));
    const id = room.join();
    send(room, id, { seq: 0, keys: 0, yaw: 0, pitch: 0, item: "Blade", team: "Tide" });
    const start = snapshot(room, room.welcome(id));
    assert.equal(start.state.arena, arena);
    assert.equal(hz, 30);
    assert.equal(start.state.countdown, 10 * hz);
    for (let t = 0; t < 10 * hz; t += 4) snapshot(room, room.advance(4));
    let seq = 0;
    let nextPing = 2;
    let changed = false;
    let equipped = false;
    const pieces = new Set();
    let result;
    for (let tick = 2; tick <= hz * 60 * 60; tick += 2) {
      const frame = snapshot(room, room.advance(2));
      if (tick >= nextPing) {
        send(room, id, { seq: ++seq, keys: 0, yaw: 0, pitch: 0, item: "Blade" });
        nextPing = tick + hz;
      }
      changed ||= frame.edits.length > 0;
      equipped ||= frame.state.players.some((p) => p.bot && p.pack.plate);
      for (const [[x, y, z], block] of frame.edits) {
        // Breakwater crews extend boarding planks at deck level instead of climbing.
        if (arena === "breakwater" && x === 0 && y === 8 && Math.abs(z) <= 16 &&
            (block === "Tide" || block === "Flare")) {
          pieces.add(block);
        }
        if (block === "Button") pieces.add("button");
        if (block.Ladder) pieces.add("ladder");
        if (block.Stair) pieces.add("stair");
      }
      if (frame.state.ended !== null) {
        result = frame.state;
        break;
      }
    }
    assert.ok(changed && result);
    assert.ok(equipped);
    const expected = arena === "breakwater" ? ["Flare", "Tide", "button"] : ["button", "ladder", "stair"];
    for (const piece of expected) assert.ok(pieces.has(piece), `${arena} missing ${piece}`);
    assert.ok(result.players[id].ack > 0);
    assert.ok(result.scores.includes(3) || result.ended === hz * 60 * 60);
    console.log(`${arena} finished at tick ${result.tick} with scores ${result.scores}`);
    for (let tick = 0; tick < hz * 10; tick += 2) snapshot(room, room.advance(2));
    const next = snapshot(room, room.welcome(id));
    assert.deepEqual(next.edits, []);
    assert.deepEqual(next.state.scores, start.state.scores);
    assert.deepEqual(next.state.players.map((p) => p.pack), start.state.players.map((p) => p.pack));
    assert.equal(next.state.players[id].bot, false);
    assert.equal(next.state.round, 2);
  });
}

test("every map supports its full roster and rejects overflow", () => {
  const room = new WebAssembly.Instance(module).exports;
  for (const [index, [path, capacity]] of spec.arenas.entries()) {
    room.init(index, 123);
    for (let id = 0; id < capacity; ++id) {
      assert.equal(room.join(), id);
      pickSide(id);
    }
    function pickSide(id) {
      send(room, id, { seq: 1, keys: 0, yaw: 0, pitch: 0, item: "Blade", team: id % 2 ? "Flare" : "Tide" });
    }
    assert.equal(room.join(), -1);
    const {state} = snapshot(room, room.welcome(capacity - 1));
    assert.equal(state.arena, path);
    assert.equal(state.players.length, capacity);
    assert.equal(new Set(state.players.map(p => p.pos.join())).size, capacity);
    assert.ok(state.players.every((p, i) => !p.bot && state.seats[i].player === i));
    for (let t = 0; t < 300; t += 4) snapshot(room, room.advance(4));
    room.leave(capacity - 1);
    const live = snapshot(room, room.advance(2));
    assert.equal(live.state.tick, 2);
    assert.equal(live.state.players.at(-1).bot, true);
  }
});

test("Wasm: a team order reaches one friendly bot and expires", () => {
  const room = new WebAssembly.Instance(module).exports;
  const hz = room.init(0);
  const seat = room.join();
  const cmd = { seq: 0, keys: 0, yaw: 0, pitch: 0, item: "Blade" };
  send(room, seat, { ...cmd, team: "Tide" });
  for (let t = 0; t < 10 * hz; t += 4) snapshot(room, room.advance(4));
  assert.equal(isCommand({ ...cmd, order: "Unknown" }), false);
  send(room, seat, { ...cmd, seq: 1, order: "Defend" });
  room.advance(1); // Odd ticks do not broadcast a frame.
  const active = snapshot(room, room.welcome(seat)).state;
  const responders = active.players.filter((p) => p.assignment);
  assert.equal(responders.length, 1);
  assert.equal(responders[0].bot, true);
  assert.equal(responders[0].id % 2, 0);
  assert.deepEqual(responders[0].assignment, ["Defend", 0, active.tick + 12 * hz]);
  for (let t = 0; t < 12 * hz; t += 4) snapshot(room, room.advance(4));
  const expired = snapshot(room, room.welcome(seat)).state;
  assert.ok(expired.players.every((p) => !p.assignment));
});
