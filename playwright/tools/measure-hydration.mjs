#!/usr/bin/env node
// playwright/tools/measure-hydration.mjs -- hydration time of a built release site, the measuring half of
// scripts/check-output-budgets.sh (backlog row 532).
//
//   node playwright/tools/measure-hydration.mjs --base http://127.0.0.1:PORT [--runs 7] [--pages /,/component/button/,...]
//                                               [--hook-delay-ms N]
//
// Hydration time is the milliseconds from navigation start to the moment `html[data-hydrated="true"]` appears (the
// signal `gotoHydrated` waits for, playwright/hydration.ts). An init script records `performance.now()` (zero at
// navigation start) in the mutation callback that sees the attribute, so the number does not include the polling
// latency of a Playwright wait.
//
// THE METHOD, built to be stable on a shared machine:
//   - one Chromium, a FRESH browser context per load (no HTTP cache, no storage between loads);
//   - one uncounted warm-up round (the server's page cache and the first process spawn are out of the numbers);
//   - the counted rounds are INTERLEAVED across the pages (each counted round visits every page before the next starts), so a slow
//     stretch of the machine lands on every page instead of on one;
//   - a counted load is kept as a sample; the budget gate takes the MEDIAN of the samples per page and a ceiling
//     derived from the measured spread (scripts/check-output-budgets.sh, "THE HYDRATION BUDGET").
// `--hook-delay-ms N` delays every `.wasm` response by N ms: the fixture that proves the gate goes red when hydration
// is slower. It changes the measurement only; nothing in the tree is edited.
//
// Output: one JSON document on stdout, `{ runs, pages: { "<route>": { samples: [ms...], min, median, max } } }`.
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const { chromium } = require(path.join(here, "..", "node_modules", "playwright"));
const { sandboxLaunchOptions } = require(path.join(here, "..", "sandbox-chromium.cjs"));

const DEFAULT_PAGES = ["/", "/component/button/", "/component/dialog/", "/component/combobox/", "/component/sidebar/", "/component/data_table/"];

function arg(name, fallback) {
  const i = process.argv.indexOf(`--${name}`);
  return i < 0 ? fallback : process.argv[i + 1];
}
const base = String(arg("base", "")).replace(/\/$/, "");
if (!base) {
  console.error("usage: measure-hydration.mjs --base <url> [--runs N] [--pages /a/,/b/] [--hook-delay-ms N]");
  process.exit(2);
}
const runs = Number(arg("runs", "7"));
const pages = String(arg("pages", DEFAULT_PAGES.join(","))).split(",").filter(Boolean);
const delayMs = Number(arg("hook-delay-ms", "0"));

const INIT = `
  window.__hydratedAt = null;
  const watch = () => {
    if (document.documentElement.dataset.hydrated === "true") { window.__hydratedAt = performance.now(); return true; }
    return false;
  };
  new MutationObserver((_, observer) => { if (watch()) observer.disconnect(); })
    .observe(document, { attributes: true, subtree: true, attributeFilter: ["data-hydrated"] });
`;

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
};

const browser = await chromium.launch({ ...sandboxLaunchOptions(), args: ["--no-sandbox"] });
const samples = Object.fromEntries(pages.map((p) => [p, []]));
try {
  for (let round = 0; round <= runs; round++) {
    for (const route of pages) {
      const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
      const page = await context.newPage();
      if (delayMs > 0) {
        await page.route("**/*.wasm", async (r) => {
          await new Promise((done) => setTimeout(done, delayMs));
          await r.continue();
        });
      }
      await page.addInitScript(INIT);
      await page.goto(base + route, { waitUntil: "load", timeout: 120_000 });
      await page.waitForFunction(() => window.__hydratedAt !== null, null, { timeout: 120_000, polling: 25 });
      const at = await page.evaluate(() => window.__hydratedAt);
      await context.close();
      if (round > 0) samples[route].push(Math.round(at));
    }
  }
} finally {
  await browser.close();
}

const out = { runs, pages: {} };
for (const route of pages) {
  const xs = samples[route];
  out.pages[route] = { samples: xs, min: Math.min(...xs), median: Math.round(median(xs)), max: Math.max(...xs) };
}
console.log(JSON.stringify(out, null, 1));
