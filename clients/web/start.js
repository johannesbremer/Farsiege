const canvas = document.getElementById("riftward");
const status = document.getElementById("status");
const progress = document.querySelector("progress");
function error(message) {
  progress.hidden = true;
  status.textContent = message;
}
canvas.addEventListener("keydown", e => {
  if (e.key === "Tab") e.preventDefault();
});
canvas.addEventListener("contextmenu", (e) => e.preventDefault());
// Only lock while playing with a mouse. Some embedded browsers and
// headless clients reject the promise, so allow a subsequent click to retry.
for (const input of document.querySelectorAll(".lobby-field")) {
  const paste = input.nextElementSibling;
  paste.addEventListener("click", async () => {
    try {
      const value = (await navigator.clipboard.readText()).trim();
      if (input.parentElement.hidden) return;
      if (!value || value.length > input.maxLength || /\s/.test(value)) throw new Error("Invalid text");
      input.value = value;
      input.dataset.edited = "";
    } catch {
      // Clipboard access may be blocked on HTTP LAN hosts. Keep native paste available.
      input.focus();
      input.select();
      paste.textContent = touch ? "HOLD" : /Mac/.test(navigator.platform) ? "⌘ V" : "CTRL V";
      setTimeout(() => { paste.textContent = "PASTE"; }, 2000);
    }
  });
  input.addEventListener("input", () => { input.dataset.edited = ""; });
  input.addEventListener("focus", () => input.select());
  input.addEventListener("keydown", event => {
    event.stopPropagation();
    if (event.key === "Escape" || event.key === "Enter") {
      event.preventDefault();
      if (event.key === "Enter") input.dataset.submit = "";
      canvas.focus();
    }
  });
}
let touch = false;
let locked = false;
async function syncPointer() {
  const play = canvas.dataset.screen === "play" && !touch && !canvas.hasAttribute("data-touch");
  if (!play && document.pointerLockElement === canvas) document.exitPointerLock();
  if (play && !document.pointerLockElement) {
    try {
      await canvas.requestPointerLock?.();
    } catch {
      // Movement within the canvas remains available.
    }
  }
}
canvas.addEventListener("pointerdown", e => {
  touch = e.pointerType !== "mouse";
  canvas.focus();
  syncPointer();
});
new MutationObserver(syncPointer).observe(canvas, { attributeFilter: ["data-screen"] });
document.addEventListener("pointerlockchange", () => {
  if (locked && !document.pointerLockElement && canvas.dataset.screen === "play" && !touch) {
    canvas.dataset.unlocked = "";
  }
  locked = document.pointerLockElement === canvas;
});
canvas.addEventListener("webglcontextlost", () => {
  canvas.removeAttribute("data-screen");
  error("The graphics connection was lost. Reload to restart the game.");
});

async function load() {
  if (!document.createElement("canvas").getContext("webgl2")) {
    error("WebGL 2 is unavailable. Enable graphics acceleration or download the desktop app.");
    return;
  }
  const { default: init } = await import("./riftward.js");
  const response = await fetch("./riftward_bg.wasm");
  if (!response.ok) throw new Error("Missing WebAssembly module");
  const total = Number(response.headers.get("content-length"));
  const compressed = response.headers.get("content-encoding");
  const reader = response.body.getReader();
  let bytes = 0;
  const stream = new ReadableStream({
    async pull(controller) {
      const { done, value } = await reader.read();
      if (done) {
        controller.close();
        status.textContent = "Starting the renderer…";
        progress.removeAttribute("value");
        return;
      }
      bytes += value.length;
      if (total && !compressed) progress.value = bytes / total;
      status.textContent = "Loading the arena  /  " + (bytes / 1048576).toFixed(1) + " MB";
      controller.enqueue(value);
    },
  });
  const wasm = new Response(stream, {headers: {"Content-Type": "application/wasm"}});
  await init({ module_or_path: wasm });
  canvas.focus();
}
load().catch((cause) => {
  console.error(cause);
  error("The arena could not load. Reload the page or download a native build.");
});
