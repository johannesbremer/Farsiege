import { DurableObject } from "cloudflare:workers";
import module from "./arena.wasm";

interface Env {
  ARENAS: DurableObjectNamespace<Battle>;
}

interface Engine {
  memory: WebAssembly.Memory;
  protocol(): number;
  init(flag: number, breakwater: number): number;
  join(): number;
  leave(id: number): void;
  input_ptr(): number;
  command(id: number, length: number): number;
  welcome(id: number): number;
  advance(steps: number): number;
  output_len(): number;
}

const encoder = new TextEncoder();
const decoder = new TextDecoder();
const version = (new WebAssembly.Instance(module).exports as unknown as Engine).protocol();
const route = /^\/v([0-9]+)\/(sunvault|breakwater)\/(core|flag)\/([a-z0-9-]{1,24})$/;

export default {
  fetch(request, env) {
    const path = new URL(request.url).pathname;
    if (path === "/health") return Response.json({ game: "riftward", version });
    if (request.method !== "GET") return new Response("GET required", { status: 405 });
    const match = route.exec(path);
    if (!match) return new Response("Unknown match", { status: 404 });
    const upgrade = request.headers.get("Upgrade")?.toLowerCase() === "websocket";
    if (match[1] !== String(version)) {
      // A failed HTTP upgrade hides its response body in browsers. Deliver a
      // close reason before creating any Durable Object or occupying a seat.
      const reason = `Incompatible room. Use a Riftward client for protocol v${version}.`;
      if (!upgrade) return new Response(reason, { status: 409 });
      const [client, socket] = Object.values(new WebSocketPair());
      socket.accept();
      socket.close(4001, reason);
      return new Response(null, { status: 101, webSocket: client });
    }
    if (!upgrade) {
      return new Response("WebSocket required", { status: 426 });
    }
    // The map, mode and room code together identify a match.
    return env.ARENAS.getByName(path).fetch(request);
  },
} satisfies ExportedHandler<Env>;

interface Seat {
  id: number;
  window: number;
  received: number;
  lastCommand: number;
}

/** One live simulation per named arena. Empty rooms drop their timer and reset on next join. */
export class Battle extends DurableObject<Env> {
  private readonly engine = new WebAssembly.Instance(module).exports as unknown as Engine;
  private readonly seats = new Map<WebSocket, Seat>();
  private timer?: ReturnType<typeof setTimeout>;
  private frameTime = 0;
  private lastTick = 0;

  async fetch(request: Request) {
    const path = new URL(request.url).pathname;
    if (this.seats.size === 0) {
      const [, , arena, mode] = path.split("/");
      this.frameTime = 1000 / this.engine.init(Number(mode === "flag"), Number(arena === "breakwater"));
      this.lastTick = Date.now();
    }
    const id = this.engine.join();
    if (id < 0) return new Response("Match full", { status: 409 });

    const [client, socket] = Object.values(new WebSocketPair());
    socket.accept();
    this.seats.set(socket, { id, window: Date.now(), received: 0, lastCommand: Date.now() });
    socket.addEventListener("message", (e) => this.receive(socket, e.data));
    socket.addEventListener("close", () => this.leave(socket));
    socket.addEventListener("error", () => this.leave(socket));
    socket.send(this.read(this.engine.welcome(id)));
    if (this.timer === undefined) this.schedule();
    return new Response(null, { status: 101, webSocket: client });
  }

  private read(ptr: number) {
    // Rust may grow memory on every call, invalidating any earlier typed array.
    return decoder.decode(new Uint8Array(this.engine.memory.buffer, ptr, this.engine.output_len()));
  }

  private receive(socket: WebSocket, message: string | ArrayBuffer) {
    const seat = this.seats.get(socket);
    if (!seat) return;
    if (typeof message !== "string" || message.length > 256) {
      this.leave(socket, 1009, "Expected a small text command");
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
    const bytes = encoder.encode(message);
    if (bytes.length > 256) {
      this.leave(socket, 1009, "Command too large");
      return;
    }
    const ptr = this.engine.input_ptr();
    new Uint8Array(this.engine.memory.buffer, ptr, bytes.length).set(bytes);
    if (!this.engine.command(seat.id, bytes.length)) {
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

  private broadcast(frame: string, now: number) {
    for (const [socket, seat] of this.seats) {
      if (now - seat.lastCommand > 30_000) {
        this.leave(socket, 1001, "Idle");
        continue;
      }
      try {
        socket.send(frame);
      } catch {
        this.leave(socket);
      }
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
