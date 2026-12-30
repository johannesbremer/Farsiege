import { snapshots } from "../../scripts/snapshots.mjs";
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { unstable_dev } from "wrangler";

let worker;
const peers = new Set();
let version;

before(async () => {
  worker = await unstable_dev("src/index.ts", {
    ip: "127.0.0.1",
    port: 0,
    inspectorPort: 0,
    config: "wrangler.jsonc",
    local: true,
    persist: false,
    logLevel: "error",
    experimental: { disableExperimentalWarning: true, disableDevRegistry: true, watch: false },
  });
  version = (await (await worker.fetch("/health")).json()).version;
  assert.ok(Number.isInteger(version) && version > 0);
});
after(async () => {
  for (const ws of peers) ws.close();
  await worker?.stop();
});

function pick(peer, team) {
  peer.send({ seq: 0, keys: 0, yaw: 0, pitch: 0, item: "Blade", team });
}

function peer(path, protocol = version, acknowledge = true) {
  const socket = new WebSocket(`ws://127.0.0.1:${worker.port}/v${protocol}/${path}`);
  peers.add(socket);
  socket.binaryType = "arraybuffer";
  const decode = snapshots();
  const frames = [];
  let wake;
  let lastTick = 0;
  let disconnect;
  socket.onmessage = ({ data }) => {
    const frame = decode(data);
    if (acknowledge && socket.readyState === WebSocket.OPEN) socket.send("ack");
    lastTick = frame.state.tick;
    frames.push(frame);
    wake?.();
  };
  const closed = new Promise((resolve) => {
    socket.onclose = (event) => {
      disconnect = `closed with ${event.code} ${event.reason}`;
      peers.delete(socket);
      resolve(event.code);
      wake?.();
    };
  });
  const until = async (test, timeout = 5000) => {
    const limit = Date.now() + timeout;
    for (;;) {
      while (frames.length) {
        const f = frames.shift();
        if (test(f)) return f;
      }
      if (socket.readyState === WebSocket.CLOSED || Date.now() > limit) {
        throw Error(`${path} ${disconnect ?? "timed out"} at tick ${lastTick}`);
      }
      await new Promise((resolve) => {
        const timer = setTimeout(resolve, 200);
        wake = () => { clearTimeout(timer); resolve(); };
      });
    }
  };
  return {
    until,
    welcome: () => until((f) => f.seat !== null),
    send: (msg) => socket.send(JSON.stringify(msg)),
    resync: () => socket.send("resync"),
    close: () => socket.close(),
    closed,
  };
}

test("routing is explicit about version, mode and upgrade", async () => {
  assert.equal((await worker.fetch("/health")).status, 200);
  assert.equal((await worker.fetch(`/v${version}/bogus/flag/test`)).status, 404);
  assert.equal((await worker.fetch(`/v${version}/breakwater/unknown/test`)).status, 404);
  assert.equal((await worker.fetch(`/v${version}/breakwater/flag/BAD`)).status, 404);
  assert.equal((await worker.fetch(`/v${version}/sunvault/core/demo`)).status, 404);
  assert.equal((await worker.fetch(`/v${version}/sunvault/flag/demo`)).status, 426);
});

test("incompatible clients see the required version before joining", { timeout: 5000 }, async () => {
  const path = "sunvault/flag/version-test";
  const current = peer(path);
  const hello = await current.welcome();
  assert.equal(hello.seat, 0);
  const wrong = version - 1;
  const response = await worker.fetch(`/v${wrong}/${path}`);
  assert.equal(response.status, 409);
  assert.match(await response.text(), new RegExp(`protocol v${version}`));
  assert.equal(await peer(path, wrong).closed, 4001);
  assert.equal(await peer(path, version + 1).closed, 4002);
  // Neither rejected join may replace the active room or claim a seat.
  pick(current, "Tide");
  await current.until(f => f.state.seats[0].player === 0 && f.state.countdown < hello.state.countdown);
  const next = peer(path);
  assert.equal((await next.welcome()).seat, 1);
  next.close();
  current.close();
});

test("players share inputs, voxel patches and automatic backfill", { timeout: 20000 }, async () => {
  const a = peer("sunvault/flag/sun");
  const hello = await a.welcome();
  assert.equal(hello.seat, 0);
  assert.equal(hello.state.players.filter((p) => p.bot).length, 8);
  pick(a, "Tide");
  assert.equal(hello.state.countdown, 300);
  a.send({ seq: 1, keys: 129, yaw: 0, pitch: -0.38, item: "Brick", craft: "Stairs" });
  await a.until(f => f.state.countdown <= 270);
  const b = peer("sunvault/flag/sun");
  const second = await b.welcome();
  assert.equal(second.seat, 1);
  pick(b, "Flare");
  assert.ok(second.state.countdown <= 270 && second.state.countdown > 0);
  const start = await b.until(f => f.state.countdown === 0, 13000);
  assert.ok(start.state.tick < 4);
  assert.deepEqual(start.state.players[0].pos, hello.state.players[0].pos);
  assert.equal(start.state.players[0].pack.stairs, 0);
  assert.deepEqual(start.edits, []);
  a.send({ seq: 1, keys: 128, yaw: 0, pitch: -0.38, item: "Brick" });
  const patch = await b.until((f) => f.edits.some(([, block]) => block === "Tide"));
  assert.equal(patch.state.players[0].bricks, 63);
  const c = peer("sunvault/flag/sun");
  const joined = await c.welcome();
  assert.equal(joined.seat, 2);
  assert.deepEqual(joined.state.seats[2], {
    player: null, required: true, random: false, name: null, name_taken: false, name_revision: 0,
  });
  pick(c, "Flare");
  await c.until(f => f.state.seats[2].player === 3);
  assert.equal(joined.state.countdown, 0);
  assert.ok(joined.edits.some((edit) => JSON.stringify(edit) === JSON.stringify(patch.edits[0])));
  const x = patch.state.players[0].pos[0];
  a.send({ seq: 2, keys: 33, yaw: 0, pitch: 0, item: "Blade" });
  const moved = await b.until((f) => f.state.players[0].pos[0] > x + 0.3);
  assert.equal(moved.state.players[0].ack, 2);
  assert.equal(moved.state.players[0].bot, false);
  a.close();
  await b.until((f) => f.state.players[0].bot);
  const next = peer("sunvault/flag/sun");
  assert.equal((await next.welcome()).seat, 0);
  const flags = peer("sunvault/flag/other");
  const other = await flags.welcome();
  assert.equal(other.seat, 0);
  assert.deepEqual(other.edits, []);
  const docks = peer("breakwater/flag/sun");
  const breakwater = await docks.welcome();
  assert.equal(breakwater.seat, 0);
  assert.equal(breakwater.state.arena, "breakwater");
  assert.deepEqual(breakwater.edits, []);
  for (const p of [b, c, next, flags, docks]) p.close();
  await Promise.all([b.closed, c.closed, next.closed, flags.closed, docks.closed]);
  const fresh = peer("sunvault/flag/sun");
  const restarted = await fresh.welcome();
  assert.equal(restarted.seat, 0);
  assert.equal(restarted.state.countdown, 300);
  assert.equal(restarted.state.tick, 0);
  assert.deepEqual(restarted.edits, []);
  fresh.close();
});

test("mining, paid gear and oriented stairs replicate to observers and late joiners", { timeout: 20000 }, async () => {
  const path = "sunvault/flag/fieldcraft";
  const miner = peer(path);
  const hello = await miner.welcome();
  assert.equal(hello.seat, 0);
  pick(miner, "Tide");
  const observer = peer(path);
  await observer.welcome();
  pick(observer, "Flare");
  await observer.until(f => f.state.countdown === 0, 14000);
  let seq = 0;
  // Aim at the silver block one cell left and three ahead of the Tide spawn.
  const send = (input) => miner.send({
    seq: ++seq, keys: 0, yaw: Math.atan2(-1, 3), pitch: Math.atan2(-1.09, Math.sqrt(10)), item: "Axe", ...input,
  });
  send({ craft: "Plate" });
  const denied = await observer.until((f) => f.state.players[0].ack === seq);
  assert.equal(denied.state.players[0].pack.plate, false);
  send({ keys: 128 });
  let refresh = denied.state.tick + 5;
  const mined = await observer.until((frame) => {
    if (frame.state.players[0].pack.iron === 3) return true;
    if (frame.state.tick >= refresh) {
      send({ keys: 128 });
      refresh = frame.state.tick + 5;
    }
    return false;
  });
  assert.ok(mined.edits.some(([pos, b]) => pos.join() === "-35,9,-5" && b === "Air"));
  assert.ok(mined.events.some((e) => e.actor === 0 && e.kind === "Iron"));
  send({ item: "Blade", craft: "Blade" });
  const armed = await observer.until((f) => f.state.players[0].pack.blade);
  assert.equal(armed.state.players[0].pack.iron, 0);
  assert.ok(armed.events.some((e) => e.kind.Craft === "Blade" && e.actor === 0));

  // Send a press and release together. Both the purchase and the click must survive coalescing.
  send({ yaw: 0, pitch: -0.38, item: "Stair", keys: 128, craft: "Stairs" });
  send({ yaw: 0, pitch: -0.38, item: "Stair" });
  const isStair = ([, block]) => block.Stair === "East";
  const built = await observer.until((f) => f.edits.some(isStair));
  assert.equal(built.state.players[0].pack.stairs, 7);
  const late = peer(path);
  const patch = await late.welcome();
  assert.ok(patch.state.players[0].pack.blade);
  assert.equal(patch.state.players[0].pack.stairs, 7);
  assert.ok(patch.edits.some(isStair));
  assert.ok(patch.edits.some(([pos, b]) => pos.join() === "-35,9,-5" && b === "Air"));
  miner.close();
  await observer.until((f) => f.state.players[0].bot);
  const replacement = peer(path);
  const fresh = await replacement.welcome();
  assert.equal(fresh.seat, 0);
  pick(replacement, "Tide");
  const taken = await replacement.until(f => f.state.seats[0].player === 0);
  assert.deepEqual(taken.state.players[0].pack, hello.state.players[0].pack);
  assert.ok(fresh.edits.some(isStair));
  for (const p of [observer, late, replacement]) p.close();
});

test("the command limit counts UTF-8 bytes before parsing", { timeout: 5000 }, async () => {
  const client = peer("sunvault/flag/utf8");
  await client.welcome();
  client.send({ name: "界".repeat(90) });
  assert.equal(await client.closed, 1009);
});

test("clients can send inputs only and cannot claim positions or another seat", { timeout: 10000 }, async () => {
  const bad = peer("sunvault/flag/invalid");
  await bad.welcome();
  const watcher = peer("sunvault/flag/invalid");
  await watcher.welcome();
  pick(watcher, "Flare");
  bad.send({ seq: 1, keys: 1, yaw: 0, pitch: 0, item: "Blade", id: 1, pos: [31, 9, 0] });
  assert.equal(await bad.closed, 1008);
  const frame = await watcher.until((f) => !f.state.players[1].bot && f.state.players[0].bot);
  assert.equal(frame.state.players[1].bot, false);
  assert.deepEqual(frame.state.scores, [0, 0]);
  watcher.close();
});

test("all eight bot slots can be taken over and a ninth join is rejected", { timeout: 15000 }, async () => {
  const full = [];
  for (let id = 0; id < 8; ++id) {
    const p = peer("sunvault/flag/full");
    full.push(p);
    const f = await p.welcome();
    assert.equal(f.seat, id);
    assert.equal(f.state.seats.filter(Boolean).length, id + 1);
  }
  const rejected = peer("sunvault/flag/full");
  assert.equal(await rejected.closed, 1006);
  for (const p of full) p.close();
});

// Optional real-time soak. These four isolated rooms run concurrently for up to one round.
if (process.env.RIFTWARD_LIVE_ROUNDS === "1") {
  test("both classic maps play a round and rematch with a connected player", { timeout: 3_690_000 }, async () => {
    async function play(arena) {
      const room = peer(`${arena}/flag/rematch`);
      const hello = await room.welcome();
      const id = hello.seat;
      pick(room, "Tide");
      let seq = 0;
      let nextPing = 0;
      let changed = false;
      const send = () => room.send({ seq: ++seq, keys: 0, yaw: 0, pitch: 0, item: "Blade" });
      const result = await room.until((frame) => {
        if (frame.state.tick >= nextPing) {
          send();
          nextPing = frame.state.tick + 30;
        }
        changed ||= frame.edits.length > 0;
        return frame.state.ended !== null;
      }, 3_660_000);
      assert.ok(changed);
      assert.equal(result.state.arena, arena);
      assert.ok(result.state.players[id].ack > 0);
      assert.equal(result.state.players[id].bot, false);
      assert.ok(result.state.scores.includes(3) || result.state.ended === 30 * 60 * 60);
      console.log(`${arena} finished at tick ${result.state.tick} with scores ${result.state.scores}`);
      const rematch = await room.until((frame) => frame.state.round > result.state.round, 15000);
      assert.deepEqual(rematch.state.scores, [0, 0]);
      assert.equal(rematch.state.players[id].bot, false);
      assert.equal(rematch.state.ended, null);
      assert.equal(rematch.state.countdown, 0);
      send();
      await room.until((frame) => frame.state.players[id].ack === seq);
      const newcomer = peer(`${arena}/flag/rematch`);
      const state = await newcomer.welcome();
      assert.equal(state.state.round, rematch.state.round);
      assert.equal(state.state.players[id].bot, false);
      assert.ok(state.edits.length < 20, "prior round's map changes must be gone");
      console.log(`${arena} kept its seat and accepted commands in round ${rematch.state.round}`);
      newcomer.close();
      room.close();
    }
    await Promise.all(["sunvault", "breakwater"].map(play));
  });
}

test("mountain routes select distinct maps and capacities", async () => {
  for (const [map, size] of Object.entries({ crags: 16, fjord: 24, caldera: 32, spires: 48, highlands: 64, summit: 128 })) {
    const client = peer(map + "/flag/peaks");
    const { state } = await client.welcome();
    assert.equal(state.arena, map);
    assert.equal(state.players.length, size);
    pick(client, "Flare");
    await client.until(f => f.state.seats[0].player === 1);
    client.close();
  }
});

test("first connection chooses room bots and Off leaves seats vacant", async () => {
  const path = "sunvault/flag/humans";
  const host = peer(path + "?bots=off");
  const hello = await host.welcome();
  assert.equal(hello.state.skill, "off");
  assert.ok(hello.state.players.every(p => p.vacant && !p.bot && p.hp === 0));
  pick(host, "Tide");
  const guest = peer(path + "?bots=hard");
  const other = await guest.welcome();
  assert.equal(other.seat, 1);
  assert.equal(other.state.skill, "off");
  pick(guest, "Flare");
  await guest.until(f => f.state.players.filter(p => !p.vacant).length === 2);
  host.close();
  await guest.until(f => f.state.players[0].vacant && !f.state.players[1].vacant);
  guest.close();
  for (const skill of ["easy", "normal", "hard"]) {
    const client = peer("sunvault/flag/" + skill + "?bots=" + skill);
    const { state } = await client.welcome();
    assert.equal(state.skill, skill);
    assert.ok(state.players.every(p => p.bot && !p.vacant));
    client.close();
  }
});

test("a stalled receiver cannot fill the room queue or interrupt another player", async () => {
  const path = "sunvault/flag/backlog";
  const slow = peer(path, version, false);
  await slow.welcome();
  const live = peer(path);
  await live.welcome();
  await live.until(f => !f.state.seats[0], 8000);
  assert.equal(await slow.closed, 4003);
  pick(live, "Tide");
  await live.until(f => f.state.seats[1].player === 0);
  live.close();
});


test("resync replaces one ack and preserves the seat and other clients' sequence", async () => {
  const path = "sunvault/flag/resync";
  const first = peer(path);
  const a = await first.welcome();
  pick(first, "Tide");
  const second = peer(path, version, false);
  const b = await second.welcome();
  pick(second, "Flare");
  await first.until(f => f.state.seats[b.seat]?.player === 1);
  second.resync();
  const fresh = await second.welcome();
  assert.equal(fresh.seat, b.seat);
  assert.equal(fresh.state.seats[b.seat].player, 1);
  assert.equal(fresh.state.players.length, 8);
  await first.until(f => f.state.countdown < fresh.state.countdown && f.state.seats[a.seat].player === 0);
  second.resync();
  assert.equal(await second.closed, 1008);
  first.close();
});

test("lobby counts connected humans by room code and active skill without joining", async () => {
  function population() {
    return new Promise((resolve, reject) => {
      const ws = new WebSocket(`ws://127.0.0.1:${worker.port}/v${version}/lobby/directory`);
      ws.onmessage = ({ data }) => resolve(JSON.parse(data));
      ws.onerror = reject;
      ws.onclose = () => reject(Error("Missing population"));
    });
  }
  assert.deepEqual(await population(), Array(8).fill(null));
  const a = peer("sunvault/flag/directory?bots=easy");
  await a.until(() => true);
  const b = peer("sunvault/flag/directory?bots=hard");
  const c = peer("crags/flag/directory");
  await b.until(() => true);
  await c.until(() => true);
  assert.deepEqual(await population(), [["easy", 2], null, ["normal", 1], null, null, null, null, null]);
  pick(a, "Random");
  const frame = await b.until(f => f.state.seats[0]?.random);
  pick(a, frame.state.seats[0].player % 2 ? "Flare" : "Tide");
  await b.until(f => f.state.seats[0]?.random === false);
  a.close();
  await b.until(f => !f.state.seats[0]);
  assert.deepEqual((await population())[0], ["easy", 1]);
  b.close();
  c.close();
});
