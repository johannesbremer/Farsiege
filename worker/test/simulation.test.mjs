// Exercise the shipped Wasm module without a wall clock or network. A human seat
// stays connected while seven bots play through a round and a terrain reset.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const module = new WebAssembly.Module(readFileSync(new URL("../src/arena.wasm", import.meta.url)));
const encoder = new TextEncoder();
const decoder = new TextDecoder();

test("Wasm: climb an eight-step bridge and land a water-assisted hit on a rival", () => {
  const room = new WebAssembly.Instance(module).exports;
  assert.equal(room.init(1, 0), 30); // Sunvault, Capture the Flag
  // Fill the six other seats with idle players. No position or inventory edits.
  for (let id = 0; id < 8; id++) assert.equal(room.join(), id);
  const forward = 1, sprint = 32, sneak = 64, attack = 128, use = 256;
  const cmd = (keys = 0, yaw = 0, item = "Blade", pitch = 0, craft) => ({ keys, yaw, pitch, item, craft });
  let seq = 0;
  const play = (ticks, a, b) => {
    let frame;
    for (let t = 0; t < ticks; t += 2) {
      seq++;
      for (const [id, input] of [a, b].entries()) {
        if (!input) continue;
        const data = encoder.encode(JSON.stringify({ seq, ...input, craft: t === 0 ? input.craft : undefined }));
        new Uint8Array(room.memory.buffer, room.input_ptr(), data.length).set(data);
        assert.equal(room.command(id, data.length), 1);
      }
      const ptr = room.advance(2);
      assert.notEqual(ptr, 0);
      frame = JSON.parse(decoder.decode(new Uint8Array(room.memory.buffer, ptr, room.output_len())));
    }
    return frame;
  };
  // Line up with the center deck, run out of spawn and meet near midfield.
  play(22, cmd(forward, Math.PI / 2), cmd(forward, -Math.PI / 2));
  play(4, cmd(), cmd());
  const west = cmd(forward | sprint, Math.PI);
  play(68, cmd(forward | sprint), west);
  play(4, cmd(), west);
  const build = forward | sneak | use;
  play(74, cmd(build, 0, "Stair", -0.82, "Stairs"), west);
  const top = play(36, cmd(build, 0, "Stair", -0.82), cmd()).state.players[0];
  assert.equal(top.pos[1], 17);
  assert.equal(top.pack.stairs, 0);
  play(82, cmd(build, 0, "Brick", -0.82));
  play(16, cmd(forward, 0, "Bucket", -1.56));
  const fall = play(16, cmd(0, 0, "Bucket", -1.56)).state.players[0];
  assert.ok(fall.pos[1] > 9 && fall.pos[1] < 10 && fall.vel[1] < -15);
  const landing = play(2, cmd(use, 0, "Bucket", -1.56));
  assert.ok(landing.events.some((e) => e.actor === 0 && e.kind === "Save"));
  assert.equal(landing.state.players[0].hp, 100);
  play(10, cmd(0, 0, "Blade", -0.2));
  const hit = play(2, cmd(attack, 0, "Blade", -0.2));
  assert.ok(hit.events.some((e) => e.actor === 0 && e.target === 1 && e.kind.DiveHit === 37));
  assert.equal(hit.state.players[0].dive, 0);
  assert.equal(hit.state.players[1].hp, 63);
});

for (const arena of ["sunvault", "breakwater"]) {
  for (const mode of ["core", "flag"]) {
    test(`Wasm: ${arena} ${mode} completes a full round and resets`, () => {
      const room = new WebAssembly.Instance(module).exports;
      const hz = room.init(Number(mode === "flag"), Number(arena === "breakwater"));
      const id = room.join();
      const read = (ptr) => {
        assert.notEqual(ptr, 0);
        const bytes = new Uint8Array(room.memory.buffer, ptr, room.output_len());
        return JSON.parse(decoder.decode(bytes));
      };
      const start = read(room.welcome(id));
      assert.equal(start.state.arena, arena);
      assert.equal(start.state.mode, mode);
      assert.equal(hz, 30);
      let seq = 0;
      let nextPing = 2;
      let changed = false;
      let equipped = false;
      const pieces = new Set();
      let result;
      for (let tick = 2; tick <= hz * 480; tick += 2) {
        const frame = read(room.advance(2));
        if (tick >= nextPing) {
          const bytes = encoder.encode(JSON.stringify({ seq: ++seq, keys: 0, yaw: 0, pitch: 0, item: "Blade" }));
          const ptr = room.input_ptr();
          new Uint8Array(room.memory.buffer, ptr, bytes.length).set(bytes);
          assert.equal(room.command(id, bytes.length), 1);
          nextPing = tick + hz;
        }
        changed ||= frame.edits.length > 0;
        equipped ||= frame.state.players.some((p) => p.bot && p.pack.plate);
        for (const [, block] of frame.edits) {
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
      assert.deepEqual([...pieces].sort(), ["button", "ladder", "stair"]);
      assert.ok(result.players[id].ack > 0);
      assert.ok(result.scores.includes(mode === "core" ? 0 : 3) || result.ended >= hz * 480);
      console.log(`${arena} ${mode} finished at tick ${result.tick} with scores ${result.scores}`);
      for (let tick = 0; tick < hz * 10; tick += 2) room.advance(2);
      const next = read(room.welcome(id));
      assert.deepEqual(next.edits, []);
      assert.deepEqual(next.state.scores, start.state.scores);
      assert.deepEqual(next.state.players.map((p) => p.pack), start.state.players.map((p) => p.pack));
      assert.equal(next.state.players[id].bot, false);
      assert.equal(next.state.round, 2);
    });
  }
}
