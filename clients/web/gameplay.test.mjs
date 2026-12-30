import { snapshots } from "../../scripts/snapshots.mjs";
import { test } from "node:test";
import assert from "node:assert/strict";
import { dragTouch, openGame, output, scenarioTimeout } from "./browser.mjs";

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
