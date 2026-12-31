import { test } from "node:test";
import assert from "node:assert/strict";
import { dragTouch, openGame, output, scenarioTimeout } from "./browser.mjs";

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

test("fullscreen follows play, pause and resume on short landscape phones", { timeout: scenarioTimeout }, async t => {
  const { page, screen, fullscreenPlay, errors } = await openGame(t, {
    viewport: { width: 812, height: 304 }, deviceScaleFactor: 2, isMobile: true,
  });
  await page.screenshot({path: output + "short-menu.png"});
  await page.touchscreen.tap(157, 178);
  await fullscreenPlay();
  await page.screenshot({path: output + "short-play.png"});
  await page.touchscreen.tap(132, 25);
  await screen("paused");
  await page.waitForFunction(() => !document.fullscreenElement);
  await page.touchscreen.tap(406, 74);
  await fullscreenPlay();
  await page.touchscreen.tap(767, 198);
  await screen("craft");
  assert.equal(await page.evaluate(() => Boolean(document.fullscreenElement)), true);
  assert.deepEqual(errors, []);
});

test("phone and mouse input follow the displayed canvas at double density", { timeout: scenarioTimeout }, async (t) => {
  const { page, screen, fullscreenPlay, errors } = await openGame(t, {
    viewport: { width: 844, height: 390 }, deviceScaleFactor: 2, isMobile: true,
  });
  assert.equal(await page.locator("#farsiege").getAttribute("data-touch"), "");
  // Use visible CSS coordinates on opposite sides of the phone. Emulated
  // high-density displays can have a backing store smaller than CSS size × DPR.
  assert.equal(await page.evaluate(() => document.fullscreenElement), null);
  await page.screenshot({path: output + "phone-menu.png"});
  await page.touchscreen.tap(165, 221);
  await fullscreenPlay();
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
  for (const [code, room] of [
    ["zh", "房间"], ["pt", "Sala"], ["id", "Ruang"],
    ["ja", "ルーム"], ["pl", "Pokój"], ["uk", "Кімната"],
  ]) {
    await page.touchscreen.tap(930, 40);
    await language(code, room);
    if (code === "zh") {
      await page.reload();
      await screen("menu");
      await language(code, room);
    }
  }
  await page.touchscreen.tap(930, 40);
  await language("en", "Room");
  assert.deepEqual(errors, []);
});
