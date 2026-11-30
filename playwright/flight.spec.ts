import { test, expect } from "./fixtures";
import type { Page } from "@playwright/test";
import { BASE_URL } from "./base-url";
import { gotoHydrated } from "./hydration";
import { demoFrame, demoRole } from "./demo-frame";
import { installFrameRecorder, readFrames } from "./frame-recorder";

/**
 * The fly-in on View Transitions (backlog row 546, `primitives/src/flight.rs`): the clicked item and the dialog's
 * `FlightTarget` share the name `dx-flight` for the flight, and the browser flies `::view-transition-group(dx-flight)` from
 * one box to the other above the dialog.
 *
 * Every case reads the frames the page paints (`installFrameRecorder`): the flight group's box, whether a view transition
 * is active, how many elements carry the name, whether the dialog is painted and which carousel slide stands at the
 * viewport's centre. While the open holds the captured page, the document renders no frame (the document's rendering is
 * suppressed), so a frame of the dialog is a frame the user sees. The animations run at a fifth of their speed (CDP
 * `Animation.setPlaybackRate`) so a close lands inside the entry on any machine.
 */

const GOTO = { timeout: 20 * 60 * 1000 };
const FRAMES = "__flightFrames";

type Box = { x: number; y: number; w: number; h: number };
type Frame = {
  /** `:active-view-transition` matches the root. */
  vt: boolean;
  /** The box of `::view-transition-group(dx-flight)` while its animation exists. */
  g: Box | null;
  /** Elements carrying `view-transition-name: dx-flight`. */
  named: number;
  /** A `dialog[open]` that is painted (visible, not transparent). */
  dlg: boolean;
  /** `dialog[open]` exists. */
  open: boolean;
  /** The `data-index` of the carousel slide at the centre of the carousel viewport. */
  slide: string | null;
};

async function record(page: Page, reducedMotion: "no-preference" | "reduce" = "no-preference") {
  await page.emulateMedia({ reducedMotion });
  await installFrameRecorder(page, FRAMES, () => {
    if (document.readyState === "loading") return null;
    const root = document.documentElement;
    const groupAnim = document
      .getAnimations()
      .some((a) => (a.effect as KeyframeEffect | null)?.pseudoElement === "::view-transition-group(dx-flight)");
    let g: { x: number; y: number; w: number; h: number } | null = null;
    if (groupAnim) {
      const cs = getComputedStyle(root, "::view-transition-group(dx-flight)");
      const m = new DOMMatrix(cs.transform === "none" ? "" : cs.transform);
      g = { x: m.e, y: m.f, w: parseFloat(cs.width), h: parseFloat(cs.height) };
    }
    const named = [...document.querySelectorAll<HTMLElement>("[data-dx-flight-source], [data-dx-flight-target]")].filter(
      (el) => el.style.getPropertyValue("view-transition-name") === "dx-flight",
    ).length;
    const dialog = document.querySelector<HTMLElement>("dialog[open]");
    const cs = dialog ? getComputedStyle(dialog) : null;
    let slide: string | null = null;
    const viewport = dialog?.querySelector<HTMLElement>("[data-slot=carousel-viewport]");
    if (viewport) {
      const v = viewport.getBoundingClientRect();
      const cx = v.x + v.width / 2;
      for (const el of viewport.querySelectorAll<HTMLElement>("[data-index]")) {
        const r = el.getBoundingClientRect();
        if (r.left <= cx && r.right > cx) slide = el.getAttribute("data-index");
      }
    }
    return {
      vt: root.matches(":active-view-transition"),
      g,
      named,
      dlg: !!cs && cs.visibility !== "hidden" && parseFloat(cs.opacity) > 0.01,
      open: !!dialog,
      slide,
    };
  });
}

const frames = (page: Page) => readFrames<Frame>(page, FRAMES);
const centre = (b: Box) => ({ x: b.x + b.w / 2, y: b.y + b.h / 2 });
const dist = (a: Box, b: Box) => Math.hypot(centre(a).x - centre(b).x, centre(a).y - centre(b).y);

async function slow(page: Page) {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Animation.enable");
  await cdp.send("Animation.setPlaybackRate", { playbackRate: 0.2 });
}

async function rect(page: Page, selector: string): Promise<Box> {
  const box = await page.locator(selector).first().boundingBox();
  expect(box, `${selector} has a box`).not.toBeNull();
  return { x: box!.x, y: box!.y, w: box!.width, h: box!.height };
}

/** The box of `selector` once two reads 200 ms apart agree (a scroller behind the dialog has come to rest). */
async function restingRect(page: Page, selector: string): Promise<Box> {
  let last = "";
  await expect
    .poll(async () => {
      const now = JSON.stringify(await rect(page, selector));
      const same = now === last;
      last = now;
      return same;
    }, { timeout: 10_000, intervals: [200] })
    .toBe(true);
  return JSON.parse(last) as Box;
}

/** The frames since `from`, once the view transition has ended and a frame without it was painted. */
async function afterFlight(page: Page, from: number) {
  await expect
    .poll(async () => {
      const f = (await frames(page)).slice(from);
      return f.some((x) => x.g) && f.at(-1)!.vt === false;
    }, { timeout: 15_000 })
    .toBe(true);
  return (await frames(page)).slice(from);
}

/** Waits until the dialog is closed (no `dialog[open]` in the last frame). */
async function closed(page: Page) {
  await expect.poll(async () => (await frames(page)).at(-1)?.open, { timeout: 15_000 }).toBe(false);
}

/**
 * The open: the group starts at the source and ends at the target, the distance from the source never turns back, one
 * element carries the name while it flies and none outside the flight.
 */
function expectFlightFromTo(flight: Frame[], source: Box, target: Box) {
  const g = flight.filter((f) => f.g).map((f) => f.g!);
  expect(g.length, "no frame of a flight group").toBeGreaterThan(2);
  const travel = dist(source, target);
  expect(travel, "the source and the target are apart").toBeGreaterThan(40);
  expect(dist(g[0], source), `the first group frame is ${dist(g[0], source).toFixed(0)}px from the source`).toBeLessThan(travel * 0.25);
  expect(dist(g.at(-1)!, target), `the last group frame is ${dist(g.at(-1)!, target).toFixed(0)}px from the target`).toBeLessThan(travel * 0.1 + 2);
  const d = g.map((b) => dist(b, source));
  expect(d.every((x, i) => i === 0 || x >= d[i - 1] - 1), `the group turned back: ${d.map((x) => x.toFixed(0))}`).toBe(true);
  expect(flight.filter((f) => f.g && f.named !== 1), "the name is on exactly one element while the group flies").toEqual([]);
  expect(flight.filter((f) => !f.vt && f.named !== 0), "an element carries the name outside the flight").toEqual([]);
}

test.describe("lightbox demo", () => {
  const URL = `${BASE_URL}/component/lightbox/`;
  const thumb = (page: Page, i: number) => demoFrame(page).locator(`[data-lightbox-thumb="${i}"]`);
  const counter = (page: Page) => page.locator("dialog[open] [data-slot=lightbox-counter]");

  async function setup(page: Page, reducedMotion: "no-preference" | "reduce" = "no-preference") {
    await record(page, reducedMotion);
    await gotoHydrated(page, URL, GOTO);
    await demoFrame(page).scrollIntoViewIfNeeded();
  }

  test("an open at the fourth item flies the thumbnail into its slide and never paints another slide", async ({ page }) => {
    await setup(page);
    const source = await rect(page, `[data-lightbox-thumb="3"] img`);
    const from = (await frames(page)).length;
    await thumb(page, 3).click();
    const flight = await afterFlight(page, from);
    await expect(counter(page)).toHaveText("4 / 8");
    const target = await rect(page, "dialog[open] [data-selected] [data-dx-flight-target]");
    expectFlightFromTo(flight, source, target);
    const painted = flight.filter((f) => f.dlg);
    expect(painted.length).toBeGreaterThan(0);
    expect(painted.filter((f) => f.slide !== "3").map((f) => f.slide), "a frame painted another slide").toEqual([]);
  });

  test("a close after paging flies from the slide shown into its own thumbnail", async ({ page }) => {
    await setup(page);
    await thumb(page, 1).click();
    await afterFlight(page, 0);
    const next = page.locator("dialog[open]").getByRole("button", { name: "Next slide" });
    await next.click();
    await next.click();
    await expect(counter(page)).toHaveText("4 / 8");
    await expect.poll(async () => (await frames(page)).at(-1)?.slide).toBe("3");
    const target = await restingRect(page, "dialog[open] [data-selected] [data-dx-flight-target]");
    const shown = await rect(page, `[data-lightbox-thumb="3"] img`);
    const opened = await rect(page, `[data-lightbox-thumb="1"] img`);
    const from = (await frames(page)).length;
    await page.keyboard.press("Escape");
    const flight = await afterFlight(page, from);
    await closed(page);
    expectFlightFromTo(flight, target, shown);
    expect(dist(flight.filter((f) => f.g).at(-1)!.g!, shown)).toBeLessThan(dist(flight.filter((f) => f.g).at(-1)!.g!, opened));
    const after = flight.filter((f, i) => i > flight.findLastIndex((x) => x.vt));
    expect(after.filter((f) => f.dlg), "the dialog was painted after the flight").toEqual([]);
  });

  test("a close during the entry plays the flight back to the thumbnail, with no frame of the dialog after it", async ({ page }) => {
    await setup(page);
    await slow(page);
    const source = await rect(page, `[data-lightbox-thumb="2"] img`);
    const from = (await frames(page)).length;
    await thumb(page, 2).click();
    await expect
      .poll(async () => {
        const g = (await frames(page)).slice(from).filter((f) => f.g).at(-1)?.g;
        return g ? dist(g, source) : 0;
      }, { timeout: 15_000, intervals: [10] })
      .toBeGreaterThan(60);
    const at = (await frames(page)).length;
    await page.keyboard.press("Escape");
    await closed(page);
    const all = (await frames(page)).slice(at);
    const g = all.filter((f) => f.g).map((f) => dist(f.g!, source));
    expect(g.length, "the flight ended at the close").toBeGreaterThan(2);
    expect(Math.max(...g.slice(1)), `the group flew on after the close: ${g.map((x) => x.toFixed(0))}`).toBeLessThanOrEqual(g[0] + 8);
    expect(g.at(-1)!, "the group ends at the thumbnail").toBeLessThan(12);
    const end = all.findLastIndex((f) => f.vt);
    expect(all.slice(end + 1).filter((f) => f.dlg), "the open dialog was painted after the flight played back").toEqual([]);
  });

  test("reduced motion opens and closes with the plain fade, with no flight", async ({ page }) => {
    await setup(page, "reduce");
    await thumb(page, 2).click();
    await expect(counter(page)).toHaveText("3 / 8");
    await expect.poll(async () => (await frames(page)).at(-1)?.dlg, { timeout: 10_000 }).toBe(true);
    await page.keyboard.press("Escape");
    await closed(page);
    const all = await frames(page);
    expect(all.filter((f) => f.g || f.vt || f.named), "a flight ran").toEqual([]);
  });

  test("a browser without startViewTransition opens and closes with the plain fade", async ({ page }) => {
    await page.addInitScript(() => {
      delete (Document.prototype as { startViewTransition?: unknown }).startViewTransition;
    });
    await setup(page);
    await thumb(page, 2).click();
    await expect(counter(page)).toHaveText("3 / 8");
    await expect.poll(async () => (await frames(page)).at(-1)?.dlg, { timeout: 10_000 }).toBe(true);
    await page.keyboard.press("Escape");
    await closed(page);
    const all = await frames(page);
    expect(all.filter((f) => f.g || f.vt || f.named), "a flight ran").toEqual([]);
  });
});

test.describe("photo wall", () => {
  const URL = `${BASE_URL}/component/virtual_grid/`;
  const VARIANT = "photo_wall";
  const counter = (page: Page) => page.locator("dialog[open] [data-slot=lightbox-counter]");

  async function setup(page: Page) {
    await record(page);
    await page.setViewportSize({ width: 1100, height: 900 });
    await gotoHydrated(page, URL, GOTO);
    const grid = demoFrame(page, VARIANT).getByRole("grid");
    await grid.scrollIntoViewIfNeeded();
    await expect(grid.locator("[data-grid-cell]").first()).toBeVisible();
    return grid;
  }

  test("the grid: an open at the fourth photo flies its tile into the slide and never paints another slide", async ({ page }) => {
    const grid = await setup(page);
    const source = await rect(page, '[data-grid-cell="0:3"] [data-photo-img]');
    const from = (await frames(page)).length;
    await grid.locator('[data-grid-cell="0:3"]').click();
    const flight = await afterFlight(page, from);
    await expect(counter(page)).toHaveText(/^4 \/ 90.000$/);
    const target = await rect(page, "dialog[open] [data-selected] [data-dx-flight-target]");
    expectFlightFromTo(flight, source, target);
    expect(flight.filter((f) => f.dlg && f.slide !== "3").map((f) => f.slide), "a frame painted another slide").toEqual([]);
  });

  test("the grid: a close after paging flies to the tile of the photo shown", async ({ page }) => {
    const grid = await setup(page);
    await grid.locator('[data-grid-cell="0:1"]').click();
    await afterFlight(page, 0);
    const next = page.locator("dialog[open]").getByRole("button", { name: "Next slide" });
    for (let i = 0; i < 3; i++) await next.click();
    await expect(counter(page)).toHaveText(/^5 \/ 90.000$/);
    await expect.poll(async () => (await frames(page)).at(-1)?.slide).toBe("4");
    // The wall behind the lightbox follows the slide; wait for its scroll to come to rest.
    await expect(grid.locator('[data-grid-cell="0:4"]')).toHaveCount(1);
    const target = await restingRect(page, "dialog[open] [data-selected] [data-dx-flight-target]");
    const from = (await frames(page)).length;
    await page.keyboard.press("Escape");
    const flight = await afterFlight(page, from);
    await closed(page);
    // The flight lands on the tile where it is: the wall may move under the flight (focus returns to it).
    const shown = await restingRect(page, '[data-grid-cell="0:4"] [data-photo-img]');
    expectFlightFromTo(flight, target, shown);
  });

  test("the grid: a tile scrolled out of the window exits plainly", async ({ page }) => {
    const grid = await setup(page);
    await grid.locator('[data-grid-cell="0:1"]').click();
    await expect(counter(page)).toHaveText(/^2 \/ 90.000$/);
    await expect.poll(async () => {
      const f = (await frames(page)).at(-1);
      return !!f && f.dlg && !f.vt;
    }).toBe(true);
    // The photo shown is 0:2; the clicked cell 0:1 stays mounted as the grid's active cell.
    await page.locator("dialog[open]").getByRole("button", { name: "Next slide" }).click();
    await expect(counter(page)).toHaveText(/^3 \/ 90.000$/);
    await grid.evaluate((el) => {
      el.scrollLeft = 20000;
      el.scrollTop = 6000;
    });
    await expect(grid.locator('[data-grid-cell="0:2"]')).toHaveCount(0);
    const from = (await frames(page)).length;
    await page.keyboard.press("Escape");
    await closed(page);
    const closing = (await frames(page)).slice(from);
    expect(closing.filter((f) => f.g || f.vt || f.named), "a flight ran to a tile that is not on screen").toEqual([]);
  });

  test("the justified layout: an open flies the tile into its slide and the close flies from the slide", async ({ page }) => {
    await setup(page);
    // photo_wall demo, button order: the layout toggle's Grid and Justified items first.
    await demoRole(page, "button", 1, VARIANT).click();
    const justified = demoFrame(page, VARIANT).locator('[data-virtual-grid="justified"]');
    await expect(justified.locator('[data-grid-index="4"]')).toBeVisible();
    const from = (await frames(page)).length;
    await justified.locator('[data-grid-index="4"] [data-photo-img]').click();
    const flight = await afterFlight(page, from);
    await expect(counter(page)).toHaveText(/^5 \/ 90.000$/);
    // The click reveals the tile (the wall can scroll before the capture), so its box is read where it rests.
    const source = await restingRect(page, '[data-grid-index="4"] [data-photo-img]');
    const target = await rect(page, "dialog[open] [data-selected] [data-dx-flight-target]");
    expectFlightFromTo(flight, source, target);
    expect(flight.filter((f) => f.dlg && f.slide !== "4").map((f) => f.slide), "a frame painted another slide").toEqual([]);
    // The close starts a flight from the slide. Where it lands is not asserted here: once the dialog closes, the
    // justified wall replaces the tile's photo with its placeholder image, so the flight's end element leaves mid-flight.
    const back = (await frames(page)).length;
    await page.keyboard.press("Escape");
    const closing = await afterFlight(page, back);
    await closed(page);
    const first = closing.find((f) => f.g)!.g!;
    expect(dist(first, target), "the close flight starts at the slide").toBeLessThan(dist(source, target) * 0.25);
  });
});

test.describe("dialog demo", () => {
  const URL = `${BASE_URL}/component/dialog/`;
  const VARIANT = "lightbox";

  async function setup(page: Page) {
    await record(page);
    await gotoHydrated(page, URL, GOTO);
    const open = demoRole(page, "button", 0, VARIANT);
    await open.scrollIntoViewIfNeeded();
    return open;
  }

  test("the thumbnail flies into the photo and back", async ({ page }) => {
    const open = await setup(page);
    const source = await rect(page, "[data-dx-flight-source]");
    await open.click();
    const flight = await afterFlight(page, 0);
    const target = await rect(page, "dialog[open] [data-dx-flight-target]");
    expectFlightFromTo(flight, source, target);
    const from = (await frames(page)).length;
    await page.keyboard.press("Escape");
    const closing = await afterFlight(page, from);
    await closed(page);
    expectFlightFromTo(closing, target, source);
  });

  test("a dialog opened without a thumbnail closes into the second thumbnail it is handed", async ({ page }) => {
    await setup(page);
    // lightbox demo, button order: the two thumbnails, then "Open without a thumbnail".
    await demoRole(page, "button", 2, VARIANT).click();
    await expect(page.locator("dialog[open]")).toBeVisible();
    expect((await frames(page)).filter((f) => f.g || f.named), "the open without a thumbnail flew").toEqual([]);
    await page.locator('dialog[open] [data-lightbox-demo="to-second"]').click();
    await expect.poll(async () => (await frames(page)).at(-1)?.dlg).toBe(true);
    const target = await rect(page, "dialog[open] [data-dx-flight-target]");
    const second = await rect(page, "[data-dx-flight-source] >> nth=1");
    const from = (await frames(page)).length;
    await page.keyboard.press("Escape");
    const closing = await afterFlight(page, from);
    await closed(page);
    expectFlightFromTo(closing, target, second);
  });

  test("a thumbnail removed while the dialog is open gives the plain exit", async ({ page }) => {
    const open = await setup(page);
    await open.click();
    await afterFlight(page, 0);
    // The dialog's first button takes the thumbnails out of the page.
    await page.locator("dialog[open]").getByRole("button").first().click();
    await expect(page.locator("[data-dx-flight-source]")).toHaveCount(0);
    const from = (await frames(page)).length;
    await page.keyboard.press("Escape");
    await closed(page);
    expect((await frames(page)).slice(from).filter((f) => f.g || f.vt || f.named), "a flight ran").toEqual([]);
  });
});
