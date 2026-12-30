import { DurableObject } from "cloudflare:workers";
import module from "./arena.wasm";

interface Env {
  RELEASE_SHA?: string;
  ARENAS: DurableObjectNamespace<Battle>;
}

type Engine = typeof import("./engine");

function loadEngine(): Engine {
  return new WebAssembly.Instance(module).exports as unknown as Engine;
}

const encoder = new TextEncoder();
const version = loadEngine().protocol();
const arenas = ["sunvault", "breakwater", "crags", "fjord", "caldera", "spires", "highlands", "summit"];
const route = /^\/v([0-9]+)\/([a-z]+)\/flag\/([a-z0-9-]{1,24})$/;

export default {
  async fetch(request, env) {
    const path = new URL(request.url).pathname;
    if (path === "/health") return Response.json({ game: "farsiege", version, release: env.RELEASE_SHA });
    if (request.method !== "GET") return new Response("GET required", { status: 405 });
    const lobby = /^\/v([0-9]+)\/lobby\/([a-z0-9-]{1,24})$/.exec(path);
    if (lobby && lobby[1] === String(version)) {
      if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
        return new Response("WebSocket required", { status: 426 });
      }
      const rooms = await Promise.all(arenas.map(arena =>
        env.ARENAS.getByName(`/v${version}/${arena}/flag/${lobby[2]}`).population()
      ));
      const [client, socket] = Object.values(new WebSocketPair());
      socket.accept();
      socket.send(JSON.stringify(rooms));
      socket.close(1000);
      return new Response(null, { status: 101, webSocket: client });
    }
    const match = route.exec(path);
    if (!match || !arenas.includes(match[2])) return new Response("Unknown match", { status: 404 });
    const upgrade = request.headers.get("Upgrade")?.toLowerCase() === "websocket";
    if (match[1] !== String(version)) {
      // A failed HTTP upgrade hides its response body in browsers. Deliver a
      // close reason before creating any Durable Object or occupying a seat.
      const outdated = Number(match[1]) < version;
      const reason = outdated
        ? `Update Farsiege to join this room (protocol v${version}).`
        : `This server needs an update. It runs protocol v${version}.`;
      if (!upgrade) return new Response(reason, { status: 409 });
      const [client, socket] = Object.values(new WebSocketPair());
      socket.accept();
      socket.close(outdated ? 4001 : 4002, reason);
      return new Response(null, { status: 101, webSocket: client });
    }
    if (!upgrade) {
      return new Response("WebSocket required", { status: 426 });
    }
    // The map and room code together identify a match.
    return env.ARENAS.getByName(path).fetch(request);
  },
} satisfies ExportedHandler<Env>;

interface Seat {
  id: number;
  window: number;
  received: number;
  lastCommand: number;
  outstanding: number[];
  lastResync?: number;
  bytes: number;
}

/** One live simulation per named arena. Empty rooms drop their timer and reset on next join. */
export class Battle extends DurableObject<Env> {
  private bots = "normal";

  population() {
    return this.seats.size ? [this.bots, this.seats.size] : null;
  }

  // An empty map can answer lobby queries without allocating a simulation.
  private instance?: Engine;
  private get engine() {
    return this.instance ??= loadEngine();
  }
  private inputCapacity = 0;
  private readonly seats = new Map<WebSocket, Seat>();
  private timer?: ReturnType<typeof setTimeout>;
  private frameTime = 0;
  private lastTick = 0;

  async fetch(request: Request) {
    const path = new URL(request.url).pathname;
    if (this.seats.size === 0) {
      const [, , arena] = path.split("/");
      // Only the first socket sets the rules. The query never changes the room ID.
      const bots = new URL(request.url).searchParams.get("bots") ?? "normal";
      const skill = ["normal", "off", "easy", "hard"].indexOf(bots);
      if (skill < 0) return new Response("Unknown bot setting", { status: 400 });
      this.bots = bots;
      this.inputCapacity = this.engine.input_capacity();
      this.frameTime = 1000 / this.engine.init(
        arenas.indexOf(arena), crypto.getRandomValues(new Uint32Array(1))[0], skill,
      );
      this.lastTick = Date.now();
    }
    const id = this.engine.join();
    if (id < 0) return new Response("Match full", { status: 409 });

    const [client, socket] = Object.values(new WebSocketPair());
    socket.accept();
    const seat: Seat = { id, window: Date.now(), received: 0, lastCommand: Date.now(), outstanding: [], bytes: 0 };
    this.seats.set(socket, seat);
    socket.addEventListener("message", (e) => this.receive(socket, e.data));
    socket.addEventListener("close", () => this.leave(socket));
    socket.addEventListener("error", () => this.leave(socket));
    this.send(socket, seat, this.read(this.engine.welcome(id)));
    if (this.seats.size > 0 && this.timer === undefined) this.schedule();
    return new Response(null, { status: 101, webSocket: client });
  }

  private read(ptr: number) {
    // Rust may grow memory on every call, invalidating any earlier typed array.
    return new Uint8Array(this.engine.memory.buffer, ptr, this.engine.output_len()).slice();
  }

  private receive(socket: WebSocket, message: string | ArrayBuffer) {
    const seat = this.seats.get(socket);
    if (!seat) return;
    if (typeof message !== "string" || message.length > this.inputCapacity) {
      this.leave(socket, 1009, "Expected a small text command");
      return;
    }
    if (message === "ack" || message === "resync") {
      const size = seat.outstanding.shift();
      if (size === undefined) return this.leave(socket, 1008, "Unexpected acknowledgement");
      seat.bytes -= size;
      if (message === "resync") {
        const now = Date.now();
        if (seat.lastResync !== undefined && now - seat.lastResync < 2000) {
          return this.leave(socket, 1008, "Too many resync requests");
        }
        seat.lastResync = now;
        this.send(socket, seat, this.read(this.engine.welcome(seat.id)));
      }
      return;
    }
    const now = Date.now();
    if (now - seat.window >= 1000) {
      seat.received = 0;
      seat.window = now;
    }
    if (++seat.received > 90) {
      this.leave(socket, 1008, "Too many inputs");
      return;
    }
    // Encode straight into the fixed Wasm buffer. The string length counts UTF-16 units.
    const ptr = this.engine.input_ptr();
    const input = new Uint8Array(this.engine.memory.buffer, ptr, this.inputCapacity);
    const { read, written } = encoder.encodeInto(message, input);
    if (read !== message.length) {
      this.leave(socket, 1009, "Command too large");
      return;
    }
    if (!this.engine.command(seat.id, written)) {
      this.leave(socket, 1008, "Invalid command");
      return;
    }
    seat.lastCommand = now;
  }

  private schedule() {
    // Simulate at 30 Hz and send one combined diff per two steps. Bound catch-up after a stall.
    const delay = Math.max(1, Math.ceil(this.lastTick + this.frameTime - Date.now()));
    this.timer = setTimeout(() => {
      this.timer = undefined;
      const now = Date.now();
      const elapsed = Math.floor((now - this.lastTick) / this.frameTime);
      if (elapsed > 0) {
        this.lastTick = elapsed > 4 ? now : this.lastTick + elapsed * this.frameTime;
        const ptr = this.engine.advance(Math.min(4, elapsed));
        if (ptr !== 0) this.broadcast(this.read(ptr), now);
      }
      if (this.seats.size > 0) this.schedule();
    }, delay);
  }

  private send(socket: WebSocket, seat: Seat, frame: Uint8Array) {
    // Bound compressed bytes and outstanding messages without
    // skipping terrain or arrow deltas that later frames depend on.
    if (seat.bytes + frame.length > 4 * 1024 * 1024 || seat.outstanding.length >= 60) {
      this.leave(socket, 4003, "Connection too slow. Rejoin the room.");
      return;
    }
    // The peer can disconnect before a welcome, resync, or regular broadcast.
    try {
      socket.send(frame);
    } catch {
      this.leave(socket);
      return;
    }
    seat.outstanding.push(frame.length);
    seat.bytes += frame.length;
  }

  private broadcast(frame: Uint8Array, now: number) {
    for (const [socket, seat] of this.seats) {
      if (now - seat.lastCommand > 30_000) {
        this.leave(socket, 1001, "Idle");
        continue;
      }
      this.send(socket, seat, frame);
    }
  }

  private leave(socket: WebSocket, code = 1000, reason = "Left arena") {
    const seat = this.seats.get(socket);
    if (!seat) return;
    this.seats.delete(socket);
    this.engine.leave(seat.id);
    try { socket.close(code, reason); } catch { /* Already closed by peer. */ }
    if (this.seats.size === 0 && this.timer !== undefined) {
      clearTimeout(this.timer);
      this.timer = undefined;
    }
  }
}
