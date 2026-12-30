import assert from "node:assert/strict";
import { mkdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

export const output = fileURLToPath(new URL("../../target/web-test/", import.meta.url));
const root = fileURLToPath(new URL("../../dist/web/", import.meta.url));

export async function openGame(t, options) {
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
  // Record activation before the launcher's fullscreen request can consume it.
  await page.addInitScript(() => {
    new MutationObserver(() => {
      window.activeOnPlay = navigator.userActivation.isActive;
    }).observe(document, { subtree: true, attributeFilter: ["data-screen"] });
  });
  const fullscreenPlay = async () => {
    await screen("play");
    // Software rendering can outlast the starting gesture. Exercise the
    // launcher's next-key fallback only when the original gesture expired.
    if (await page.evaluate(() => window.activeOnPlay === false && !document.fullscreenElement)) {
      await page.keyboard.press("F8");
    }
    await page.waitForFunction(() => document.fullscreenElement === document.documentElement);
  };
  await page.goto(site);
  await screen("menu");
  return { page, screen, fullscreenPlay, errors };
}

export async function dragTouch(page, x, y, destination) {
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
export const scenarioTimeout = 10 * 60_000;
