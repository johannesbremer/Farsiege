import { snapshots } from "../../scripts/snapshots.mjs";
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const output = fileURLToPath(new URL("../../target/web-test/", import.meta.url));
const root = fileURLToPath(new URL("../../dist/web/", import.meta.url));

async function openGame(t, options) {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
    args: ["--enable-unsafe-swiftshader", "--use-angle=swiftshader"],
  });
  t.after(() => browser.close());
  await mkdir(output, { recursive: true });
  const page = await browser.newPage({ hasTouch: true, ...options });
  const errors = [];
  page.on("pageerror", e => { errors.push(e.message); console.error(e); });
  page.on("console", m => {
    if (m.type() === "error") { errors.push(m.text()); console.error(m.text()); }
    if (process.env.VERBOSE) console.log(m.type(), m.text().slice(0, 900));
  });
  const site = process.env.RIFTWARD_SITE || "http://127.0.0.1:8787/Farsiege/";
  // Mount the actual distribution under a project subpath with no external server.
  if (!process.env.RIFTWARD_SITE) {
    // Fulfilled fixtures have no network address space in Chromium. Scope the
    // loopback permission to this temporary browser context and this origin.
    if (process.env.RIFTWARD_WEB_ROOM) {
      await page.context().grantPermissions(["local-network-access"], { origin: new URL(site).origin });
    }
    await page.route(site + "**", async route => {
      const file = route.request().url().slice(site.length).split("?")[0] || "index.html";
      if (!/^[\w.-]+$/.test(file)) return route.abort();
      await route.fulfill({ path: root + file });
    });
  }
  page.setDefaultTimeout(90000);
  const screen = async name => {
    try {
      await page.locator('#farsiege[data-screen="' + name + '"]').waitFor();
    } catch (e) {
      console.error("Expected", name, "but the game reported", await page.locator("#farsiege").getAttribute("data-screen"));
      await page.screenshot({path: output + "error.png"});
      assert.deepEqual(errors, []);
      throw e;
    }
  };
  await page.goto(site);
  await screen("menu");
  return { page, screen, errors };
}

async function dragTouch(page, x, y, destination) {
  const session = await page.context().newCDPSession(page);
  for (const [type, touchPoints] of [
    ["touchStart", [{ x, y }]],
    ["touchMove", [{ x: destination, y }]],
    ["touchEnd", []],
  ]) {
    await session.send("Input.dispatchTouchEvent", { type, touchPoints });
  }
  await session.detach();
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
}

// SwiftShader renders the full arena on the CPU. Budget for repeated screen
// transitions separately from the per-action and network timeouts.
const scenarioTimeout = 10 * 60_000;

test("only lobby inventory changes persist", { timeout: scenarioTimeout }, async t => {
  const { page, screen, errors } = await openGame(t, { viewport: { width: 1024, height: 608 } });
  const saved = () => page.evaluate(() => JSON.parse(localStorage.getItem("riftward.belt")));
  await dragTouch(page, 599, 491, 970);
  const expected = ["Button", "Bow", "Axe", "Brick", "Bucket", "Tnt", "Ladder", "Stair", "Blade"];
  assert.deepEqual(await saved(), expected);
  await page.reload();
  await screen("menu");
  // Keep the slot comparison in touch mode on both sides of the match boundary.
  await page.touchscreen.tap(244, 344);
  await screen("play");
  await page.keyboard.press("Escape");
  await screen("paused");
  const firstSlot = () => page.screenshot({ clip: { x: 310, y: 336, width: 32, height: 28 } });
  const before = await firstSlot();
  await dragTouch(page, 326, 350, 698);
  assert.notDeepEqual(await firstSlot(), before);
  assert.deepEqual(await saved(), expected);
  await page.touchscreen.tap(512, 490);
  await screen("menu");
  await page.keyboard.press("Enter");
  await screen("play");
  await page.keyboard.press("Escape");
  await screen("paused");
  assert.deepEqual(await firstSlot(), before);
  const sensitivity = () => page.screenshot({ clip: { x: 634, y: 233, width: 28, height: 24 } });
  const original = await sensitivity();
  const nextFrame = () => page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  await page.keyboard.press("-");
  await nextFrame();
  assert.notDeepEqual(await sensitivity(), original);
  await page.keyboard.press("Shift+Equal");
  await nextFrame();
  assert.deepEqual(await sensitivity(), original);
  await page.keyboard.press("n");
  await page.locator("#playerName").waitFor();
  await page.locator("#playerName").fill("Riley");
  await page.keyboard.press("Enter");
  await page.locator("#playerName").waitFor({ state: "hidden" });
  await page.keyboard.press("r");
  await screen("play");
  await page.keyboard.press("Escape");
  await screen("paused");
  await page.keyboard.press("l");
  await screen("menu");
  assert.deepEqual(errors, []);
});

test("an outdated browser can reload fresh game assets from the lobby", async t => {
  const { page, screen } = await openGame(t, { viewport: { width: 1024, height: 608 }, locale: "en" });
  await page.routeWebSocket("**/*", socket => socket.close({ code: 4001, reason: "Update required" }));
  const reload = page.getByRole("button", { name: "Reload to update" });
  assert.equal(await reload.isVisible(), false);
  await page.touchscreen.tap(335, 276);
  await page.getByRole("textbox", { name: "Server" }).waitFor();
  await page.touchscreen.tap(244, 414);
  await reload.waitFor();
  await screen("menu");
  const wasm = page.waitForRequest(request => request.url().includes("farsiege_bg.wasm?update="));
  await reload.click();
  await wasm;
  await screen("menu");
  assert.equal(await reload.isVisible(), false);
});

test("the packaged client plays with keyboard, mouse and touch", { timeout: 2 * scenarioTimeout }, async (t) => {
  const { page, screen, errors } = await openGame(t, { viewport: { width: 1024, height: 608 } });
  const canvas = page.locator("#farsiege");
  assert.match(await canvas.getAttribute("aria-label"), /F1/);
  await page.screenshot({ path: output + "menu.png" });
  await page.keyboard.press("Enter");
  await screen("play");
  await page.waitForFunction(() => document.fullscreenElement === document.documentElement);
  await page.keyboard.press("e");
  await screen("craft");
  await page.screenshot({ path: output + "craft.png" });
  await page.keyboard.press("1");
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  await page.screenshot({ path: output + "craft-shortage.png" });
  await page.keyboard.press("5");
  await screen("play");
  await page.keyboard.press("Escape");
  await screen("paused");
  await page.waitForFunction(() => !document.fullscreenElement);
  await page.mouse.click(512, 490);
  await screen("menu");

  // A phone can start, use the belt and crafting panel, and leave with taps alone.
  await page.touchscreen.tap(128, 565);
  await screen("guide");
  assert.doesNotMatch(await canvas.getAttribute("aria-label"), /F1/);
  await page.screenshot({path: output + "touch-guide.png"});
  await page.touchscreen.tap(836, 69);
  await screen("menu");
  await page.screenshot({path: output + "touch-menu.png"});
  await page.touchscreen.tap(244, 344);
  await screen("play");
  await page.waitForFunction(() => document.fullscreenElement === document.documentElement);
  await page.screenshot({path: output + "touch.png"});
  await page.touchscreen.tap(955, 446);
  await screen("craft");
  await page.touchscreen.tap(646, 338);
  await screen("play");
  await page.touchscreen.tap(235, 40);
  await screen("paused");
  await page.waitForFunction(() => !document.fullscreenElement);
  await page.screenshot({path: output + "touch-pause.png"});
  const mode = async active => {
    await page.locator(active ? "#farsiege[data-touch]" : "#farsiege:not([data-touch])").waitFor();
    assert.equal((await canvas.getAttribute("aria-label")).includes("F1"), !active);
  };
  await page.touchscreen.tap(618, 287);
  await mode(false);
  await page.touchscreen.tap(512, 165);
  await screen("play");
  await mode(false);
  await page.keyboard.press("Escape");
  await screen("paused");
  await page.waitForFunction(() => !document.fullscreenElement);
  await page.screenshot({path: output + "mouse-pause.png"});
  await page.mouse.click(618, 287);
  await mode(true);
  await page.keyboard.press("t");
  await mode(false);
  await page.touchscreen.tap(618, 287);
  await mode(true);
  await page.touchscreen.tap(512, 490);
  await screen("menu");
  if (process.env.RIFTWARD_WEB_ROOM) {
    await page.touchscreen.tap(690, 289); // Bots off
    await page.touchscreen.tap(335, 276);
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
    const server = page.getByRole("textbox", { name: "Server" });
    await server.waitFor();
    assert.equal(await server.inputValue(), "ws://127.0.0.1:8787");
    assert.equal(await page.locator(".lobby-row button").count(), 0);
    await server.fill("ws://127.0.0.1:8767");
    await server.press("End");
    await server.press("ArrowLeft");
    await server.press("Backspace");
    await page.keyboard.insertText("8");
    assert.equal(await server.inputValue(), "ws://127.0.0.1:8787");
    await page.screenshot({path: output + "online.png"});
    const decode = snapshots();
    let latest;
    page.on("websocket", ws => {
      if (ws.url().includes("/flag/")) ws.on("framereceived", ({payload}) => { latest = decode(payload); });
    });
    const [socket] = await Promise.all([
      page.waitForEvent("websocket", ws => ws.url().includes("/flag/")),
      page.touchscreen.tap(244, 414),
    ]);
    assert.match(socket.url(), /\/v[1-9][0-9]*\/sunvault\/flag\/public\?bots=off$/);
    await screen("teams");
    await socket.waitForEvent("framereceived", {
      timeout: 5000, predicate: () => latest.state.countdown > 0,
    });
    await page.touchscreen.tap(378, 268);
    await socket.waitForEvent("framereceived", {
      timeout: 5000, predicate: () => {
        const {state} = latest;
        return state.skill === "off" && state.seats[0].player === 0 &&
          state.players.slice(1).every(p => p.vacant && !p.bot);
      },
    });
    await page.screenshot({path: output + "countdown.png"});
    await socket.waitForEvent("framereceived", {
      timeout: 18000, predicate: () => latest.state.countdown === 0,
    });
    await screen("play");
    const command = async (x, y, matches) => {
      const [msg] = await Promise.all([
        socket.waitForEvent("framesent", {
          timeout: 15000,
          predicate: ({ payload }) => payload !== "ack" && matches(JSON.parse(payload)),
        }),
        page.touchscreen.tap(x, y),
      ]);
      return JSON.parse(msg.payload);
    };
    await command(363, 559, input => input.item === "Bow");
    await command(413, 559, input => input.item === "Axe");
    await command(512, 559, input => input.item === "Bucket");
    // Toggle Crouch below the pad center, then tap Jump on the left.
    await command(864, 538, input => (input.keys & 64) !== 0);
    const jump = await command(773, 446, input => (input.keys & 80) === 80);
    // Verify that the authoritative simulation received the combined command.
    await socket.waitForEvent("framereceived", {
      timeout: 15000,
      predicate: () => latest.state.players.some(
        p => !p.bot && p.ack >= jump.seq && p.item === "Bucket" && p.sneaking
      ),
    });
    // Simulate a tab that stops drawing while the room keeps sending edits.
    // Resume after 60 real snapshots, enough to overflow the former 50-frame queue.
    await page.evaluate(() => {
      const request = window.requestAnimationFrame;
      const pending = [];
      window.requestAnimationFrame = callback => pending.push(callback);
      window.resumeRendering = () => {
        window.requestAnimationFrame = request;
        for (const callback of pending) request.call(window, callback);
        delete window.resumeRendering;
      };
    });
    let received = 0;
    try {
      await socket.waitForEvent("framereceived", {timeout: 15000, predicate: () => ++received >= 60});
    } finally {
      await page.evaluate(() => window.resumeRendering());
    }
    // Swap the weapons while paused, then check the new slot against the live room.
    await page.keyboard.press("Escape");
    await screen("paused");
    await dragTouch(page, 373, 350, 419);
    assert.equal(await page.evaluate(() => localStorage.getItem("riftward.belt")), null);
    await page.touchscreen.tap(512, 176);
    await screen("play");
    // An input after the stall must reach the same room and be acknowledged.
    const resumed = await command(366, 559, input => input.item === "Axe" && input.seq > jump.seq);
    await socket.waitForEvent("framereceived", {
      timeout: 15000,
      predicate: () => latest.state.players.some(
        p => !p.bot && p.ack >= resumed.seq && p.item === "Axe"
      ),
    });
    await page.keyboard.press("Escape");
    await screen("paused");
    await page.touchscreen.tap(512, 454);
    await screen("menu");
  }
  assert.deepEqual(errors, []);
});

test("fullscreen follows play, pause and resume on short landscape phones", { timeout: scenarioTimeout }, async t => {
  const { page, screen, errors } = await openGame(t, {
    viewport: { width: 812, height: 304 }, deviceScaleFactor: 2, isMobile: true,
  });
  await page.screenshot({path: output + "short-menu.png"});
  await page.touchscreen.tap(157, 178);
  await screen("play");
  await page.waitForFunction(() => document.fullscreenElement === document.documentElement);
  await page.screenshot({path: output + "short-play.png"});
  await page.touchscreen.tap(132, 25);
  await screen("paused");
  await page.waitForFunction(() => !document.fullscreenElement);
  await page.touchscreen.tap(406, 74);
  await screen("play");
  await page.waitForFunction(() => document.fullscreenElement === document.documentElement);
  await page.touchscreen.tap(767, 198);
  await screen("craft");
  assert.equal(await page.evaluate(() => Boolean(document.fullscreenElement)), true);
  assert.deepEqual(errors, []);
});

test("phone and mouse input follow the displayed canvas at double density", { timeout: scenarioTimeout }, async (t) => {
  const { page, screen, errors } = await openGame(t, {
    viewport: { width: 844, height: 390 }, deviceScaleFactor: 2, isMobile: true,
  });
  assert.equal(await page.locator("#farsiege").getAttribute("data-touch"), "");
  // Use visible CSS coordinates on opposite sides of the phone. Emulated
  // high-density displays can have a backing store smaller than CSS size × DPR.
  assert.equal(await page.evaluate(() => document.fullscreenElement), null);
  await page.screenshot({path: output + "phone-menu.png"});
  await page.touchscreen.tap(165, 221);
  await screen("play");
  await page.waitForFunction(() => document.fullscreenElement === document.documentElement);
  await page.screenshot({path: output + "phone-play.png"});
  // Above the Craft label, inside the extended right sector.
  await page.touchscreen.tap(787, 222);
  await screen("craft");
  await page.screenshot({path: output + "phone-craft.png", scale: "css"});
  // A hybrid device can go back to using a mouse after a touch.
  await page.mouse.click(628, 92);
  await screen("play");
  assert.match(await page.locator("#farsiege").getAttribute("aria-label"), /F1/);
  await page.keyboard.press("Escape");
  await screen("paused");
  await page.waitForFunction(() => !document.fullscreenElement);
  await page.mouse.click(422, 314);
  await screen("menu");
  assert.deepEqual(errors, []);
});

test("the lobby switches language and remembers it across reloads", { timeout: scenarioTimeout }, async t => {
  const { page, screen, errors } = await openGame(t, {
    viewport: { width: 1024, height: 608 }, locale: "fr-CA",
  });
  const language = async (code, room) => {
    await page.locator(`html[lang="${code}"] #room[aria-label="${room}"]`).waitFor({ state: "attached" });
    await page.screenshot({path: output + "menu-" + code + ".png"});
  };
  await language("fr", "Salon");
  for (const [code, room] of [["de", "Raum"], ["es", "Sala"], ["it", "Stanza"]]) {
    if (code === "es") await page.keyboard.press("l");
    else await page.mouse.click(930, 40);
    await language(code, room);
  }
  await page.reload();
  await screen("menu");
  await language("it", "Stanza");
  await page.touchscreen.tap(930, 40);
  await language("en", "Room");
  assert.deepEqual(errors, []);
});
