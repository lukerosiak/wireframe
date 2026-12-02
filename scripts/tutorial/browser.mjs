// Opens the app's frontend (the Vite dev server) in Chrome with the fake
// backend standing in for Tauri. Used by shoot.mjs to take the tutorial's
// screenshots; also handy for poking at the UI from a script.

import { readFileSync, existsSync } from "node:fs";
import puppeteer from "puppeteer-core";

const CHROME = [
  process.env.CHROME_PATH,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/usr/bin/google-chrome-stable",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
].find((p) => p && existsSync(p));

const backend = readFileSync(new URL("./fake-backend.js", import.meta.url), "utf8");
export const DIR = "/Users/demo/Larkspur/wireframe";
export const URL_ = process.env.APP_URL ?? "http://localhost:1420/";

export async function launch() {
  if (!CHROME) throw new Error("Chrome not found: set CHROME_PATH");
  return puppeteer.launch({ executablePath: CHROME, headless: true, args: ["--force-color-profile=srgb"] });
}

/**
 * A page showing the app. `state` is the per-vault UI state the Shell keeps
 * in localStorage (open, right, sidebar, recent, pinned, collapsed, showRefs).
 */
export async function openApp(browser, state = {}, { width = 1280, height = 800, dark = false } = {}) {
  const page = await browser.newPage();
  await page.setViewport({ width, height, deviceScaleFactor: 2 });
  await page.emulateMediaFeatures([{ name: "prefers-color-scheme", value: dark ? "dark" : "light" }]);
  page.on("pageerror", (e) => console.error("page error:", e.message));
  page.on("console", (m) => {
    if (m.type() === "error" || m.type() === "warn") console.error(`console.${m.type()}:`, m.text());
  });
  await page.evaluateOnNewDocument(
    (dir, state) => {
      try {
        // A fresh page every time: no state left over from the last shot.
        localStorage.clear();
        for (const [k, v] of Object.entries(state)) localStorage.setItem(`wireframe:${dir}:${k}`, JSON.stringify(v));
      } catch {}
    },
    DIR,
    state,
  );
  await page.evaluateOnNewDocument(backend);
  await page.goto(URL_, { waitUntil: "networkidle0" });
  await page.waitForSelector("section.block", { timeout: 10000 }).catch(() => {});
  await settle(page);
  return page;
}

/** Let Svelte, CodeMirror and image loads finish. */
export async function settle(page, ms = 400) {
  await new Promise((r) => setTimeout(r, ms));
}
