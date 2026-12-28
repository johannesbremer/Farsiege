const canvas = document.getElementById("farsiege");
const status = document.getElementById("status");
const progress = document.querySelector("progress");
// The packaging script embeds these strings before WebAssembly starts.
const languages = /* WEB_LOCALES */ {};
const root = document.documentElement;
const supported = tag => Object.hasOwn(languages, tag) ? tag : null;
let saved;
try { saved = localStorage.getItem("riftward.language"); } catch { /* Storage is optional. */ }
root.lang = supported(saved) || supported(navigator.language.split("-")[0].toLowerCase()) || "en";
let strings;
function translate() {
  strings = languages[root.lang] || languages.en;
  canvas.setAttribute("aria-label", strings.canvas);
  progress.setAttribute("aria-label", strings.loading);
  document.querySelector("#rotate p").textContent = strings.rotate;
  document.getElementById("downloads").textContent = strings.downloads;
  document.getElementById("controls").textContent = strings.controls;
  for (const id of ["room", "server", "playerName"]) {
    const field = document.getElementById(id);
    field.setAttribute("aria-label", strings[id]);
    const button = field.nextElementSibling;
    button.setAttribute("aria-label", id === "playerName" ? strings.pasteName : id === "room" ? strings.pasteRoom : strings.pasteServer);
    button.textContent = strings.paste;
  }
}
translate();
status.textContent = strings.loading + "…";
new MutationObserver(translate).observe(root, { attributeFilter: ["lang"] });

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
      paste.textContent = touch ? strings.hold : /Mac/.test(navigator.platform) ? "⌘ V" : "CTRL V";
      setTimeout(() => { paste.textContent = strings.paste; }, 2000);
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
  error(strings.lost);
});

async function load() {
  if (!document.createElement("canvas").getContext("webgl2")) {
    error(strings.webgl);
    return;
  }
  const { default: init } = await import("./farsiege.js");
  const response = await fetch("./farsiege_bg.wasm");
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
        status.textContent = strings.starting;
        progress.removeAttribute("value");
        return;
      }
      bytes += value.length;
      if (total && !compressed) progress.value = bytes / total;
      status.textContent = strings.loading + "  /  " + (bytes / 1048576).toLocaleString(root.lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) + " MB";
      controller.enqueue(value);
    },
  });
  const wasm = new Response(stream, {headers: {"Content-Type": "application/wasm"}});
  await init({ module_or_path: wasm });
  canvas.focus();
}
load().catch((cause) => {
  console.error(cause);
  error(strings.failed);
});
