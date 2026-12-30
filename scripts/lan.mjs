// Only forward game routes from the selected private subnet. Never proxy Wrangler's dev endpoints.
import http from "node:http";
import net from "node:net";
import { networkInterfaces } from "node:os";
import { createReadStream, statSync } from "node:fs";
const nic = networkInterfaces()[process.argv[2] || "en0"]?.find(
  (n) =>
    n.family === "IPv4" &&
    !n.internal &&
    /^(192\.168\.|10\.|172\.(1[6-9]|2\d|3[01])\.)/.test(n.address),
);
if (!nic) throw Error("Select a private LAN interface");
const local = (ip) =>
  net.isIPv4(ip) &&
  ip
    .split(".")
    .every(
      (v, i) =>
        ((+v ^ +nic.address.split(".")[i]) & +nic.netmask.split(".")[i]) === 0,
    );
const url = nic.address + ":8787";
const files = new Map(
  Object.entries({
    "index.html": "text/html",
    "farsiege.js": "text/javascript",
    "start.js": "text/javascript",
    "farsiege_bg.wasm": "application/wasm",
    "farsiege.png": "image/png",
    "OFL.txt": "text/plain",
    "BarlowCondensed-ExtraBoldItalic.ttf": "font/ttf",
  }),
);
const server = http.createServer((req, res) => {
  if (
    !local(req.socket.remoteAddress) ||
    req.headers.host !== url ||
    req.method !== "GET"
  )
    return res.writeHead(403).end();
  if (req.url === "/health")
    return fetch("http://127.0.0.1:8787/health")
      .then((r) => r.text())
      .then((t) =>
        res.writeHead(200, { "Content-Type": "application/json" }).end(t),
      )
      .catch(() => res.writeHead(503).end());
  const file = req.url === "/" ? "index.html" : req.url.slice(1);
  if (!files.has(file)) return res.writeHead(404).end();
  const path = new URL("../dist/web/" + file, import.meta.url);
  try {
    res.writeHead(200, {
      "Content-Type": files.get(file),
      "Content-Length": statSync(path).size,
    });
    createReadStream(path)
      .on("error", () => res.destroy())
      .pipe(res);
  } catch {
    res.writeHead(404).end();
  }
});
server.on("upgrade", (req, socket, head) => {
  const key = req.headers["sec-websocket-key"];
  if (
    !local(socket.remoteAddress) ||
    req.headers.host !== url ||
    req.method !== "GET" ||
    (req.headers.origin && req.headers.origin !== "http://" + url) ||
    !/^\/v\d+\/(?:lobby|(?:sunvault|breakwater|crags|fjord|caldera|spires|highlands|summit)\/flag)\/[a-z0-9-]{1,24}(?:\?bots=(?:off|easy|normal|hard))?$/.test(req.url) ||
    !/^[a-zA-Z0-9+/]{22}==$/.test(key || "")
  )
    return socket.destroy();
  const upstream = net.connect(8787, "127.0.0.1", () => {
    upstream.write(
      "GET " +
        req.url +
        " HTTP/1.1\r\nHost: 127.0.0.1:8787\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: " +
        key +
        "\r\n\r\n",
    );
    if (head.length) upstream.write(head);
    socket.pipe(upstream).pipe(socket);
  });
  socket
    .on("error", () => upstream.destroy())
    .on("close", () => upstream.destroy());
  upstream
    .on("error", () => socket.destroy())
    .on("close", () => socket.destroy());
});
server.listen(8787, nic.address, () =>
  console.log("Farsiege LAN http://" + url),
);
