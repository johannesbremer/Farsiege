// Independent Node observer for the room, packaging and browser integration tests.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

let observer;
const decoder = new TextDecoder();
function unpack(bytes) {
  observer ??= new WebAssembly.Instance(new WebAssembly.Module(
    readFileSync(new URL("../target/snapshot_observer.wasm", import.meta.url))
  )).exports;
  const input = observer.reserve(bytes.byteLength);
  new Uint8Array(observer.memory.buffer, input, bytes.byteLength).set(new Uint8Array(bytes));
  const output = observer.unpack();
  return JSON.parse(decoder.decode(new Uint8Array(observer.memory.buffer, output, observer.size())));
}

export function snapshots(validate = () => {}) {
  let previous, players, tick;
  return (bytes) => {
    const packet = unpack(bytes);
    validate(packet);
    const { frame, seq, base, changes } = packet;
    if (frame.seat === null && previous !== undefined) assert.equal(seq, (previous + 1) >>> 0);
    if (base === null) {
      assert.equal(changes.length, 0);
      players = frame.state.players;
    } else {
      assert.equal(base, previous);
      assert.equal(frame.state.players.length, 0);
      const state = frame.state;
      const predict = state.countdown === 0 && state.ended === null && state.tick > tick
        && Math.floor(state.tick / 6) === Math.floor(tick / 6);
      const f = Math.fround;
      const dt = f((state.tick - tick) * f(1 / 30));
      players = players.map((p) => {
        if (!predict || !p.bot || p.vacant || p.hp <= 0 || state.flags.some(flag => flag.Held === p.id)) return p;
        const pos = p.pos.map((v, i) => f(f(v) + f(f(p.vel[i]) * dt)));
        return { ...p, pos };
      });
      for (const patch of changes) {
        assert.equal(players[patch.id].id, patch.id);
        players[patch.id] = { ...players[patch.id], ...patch };
      }
      frame.state.players = players;
    }
    tick = frame.state.tick;
    previous = seq;
    return frame;
  };
}
