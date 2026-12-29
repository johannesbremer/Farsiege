import { snapshots } from "../../scripts/snapshots.mjs";
// Observe the installed client from a separate seat. A successful launch or a
// screenshot of a connection error alone would not demonstrate multiplayer.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";

const [screenshot, command, ...args] = process.argv.slice(2);
const host = "127.0.0.1:8787";
const { version } = await (await fetch(`http://${host}/health`)).json();
const observer = new WebSocket(`ws://${host}/v${version}/sunvault/flag/flatpak-test`);
observer.binaryType = "arraybuffer";
const decode = snapshots();
try {
  const [welcome] = await once(observer, "message", { signal: AbortSignal.timeout(10000) });
  const { seat } = decode(welcome.data);
  observer.send("ack");
  assert.equal(seat, 0);
  let acknowledged = false;
  observer.addEventListener("message", ({ data }) => {
    observer.send("ack");
    const { players, seats } = decode(data).state;
    acknowledged ||= seats.some((s, i) => i !== seat && s?.player != null && players[s.player].ack > 0);
  });
  const game = spawn(command, [...args, "--mute", "--server", "ws://127.0.0.1:8787", "--join", "flatpak-test", "--screenshot", screenshot], {
    stdio: "inherit",
  });
  const [code] = await once(game, "exit");
  assert.equal(code, 0);
  assert.ok(acknowledged, "No input from the installed game reached the other client");
  console.log("The second seat sent input acknowledged by the authoritative room.");
} finally {
  observer.close();
}
