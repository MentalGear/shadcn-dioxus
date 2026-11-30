import { test, expect } from "./fixtures";
import type { Page } from "@playwright/test";
import { BASE_URL } from "./base-url";
import { demoFrame, demoRole } from "./demo-frame";
import { gotoHydrated } from "./hydration";
import { installFrameRecorder, readFrames } from "./frame-recorder";

/**
 * A carousel that mounts at slide `k` shows slide `k` on its first painted frame, with no slide and no jump (backlog
 * row 545). The Lightbox is the carousel's one consumer that mounts at a non-first slide: it opens on the thumbnail or
 * tile pressed, so the windowed carousel (`CarouselVirtualContent`) inside its dialog must start at that item.
 *
 * Every animation frame from the click until the dialog's entry has ended is judged: the slide the lightbox settles on
 * (`k`, read once the entry is over) must be mounted in every frame in which the dialog is open, and its centre must
 * be where it rests after the open. `positioned` is `use_carousel_positioned`, read from the carousel root's
 * `data-positioned`: false at the mount, true once the scroller rests at the selected slide, never false again.
 */

const GOTO = { timeout: 20 * 60 * 1000 };
const FRAMES = "__carouselOpenFrames";
const TASKS = "__carouselOpenTasks";
const WALL_URL = `${BASE_URL}/component/virtual_grid/`;
const LIGHTBOX_URL = `${BASE_URL}/component/lightbox/`;
const WALL = "photo_wall";
const JUSTIFIED_TOGGLE = 1; // photo_wall demo, button order: Grid, Justified, jump to random photo

type Frame = {
  /** data-index -> the slide's centre minus the scroller's centre, in px, for every mounted slide. */
  offs: Record<string, number>;
  scrollLeft: number;
  /** The scroller's width in px. */
  w: number;
  positioned: string | null;
};

const dialog = (page: Page) => page.locator("dialog[open]");

/** What the page shows of the carousel in the lightbox dialog, or null while no dialog is open. */
function sampleCarousel(): Frame | null {
  const dlg = document.querySelector("dialog[open]");
  const root = dlg?.querySelector("[data-dx-lightbox-carousel]");
  const scroller = root?.querySelector<HTMLElement>(".dx-carousel-content");
  if (!dlg || !root || !scroller) return null;
  const s = scroller.getBoundingClientRect();
  const offs: Record<string, number> = {};
  for (const slide of scroller.querySelectorAll<HTMLElement>(":scope > [data-index]")) {
    const r = slide.getBoundingClientRect();
    offs[slide.dataset.index!] = r.x + r.width / 2 - (s.x + s.width / 2);
  }
  return { offs, scrollLeft: scroller.scrollLeft, w: Math.round(s.width), positioned: root.getAttribute("data-positioned") };
}

async function record(page: Page) {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await installFrameRecorder(page, FRAMES, sampleCarousel);
  await installFrameRecorder(page, TASKS, sampleCarousel, { perTask: true });
}

/** The slide the lightbox has settled on, once its entry is over. */
async function settledIndex(page: Page): Promise<number> {
  await expect(dialog(page)).toBeVisible();
  // the entry is over once no animation or transition runs in the dialog
  await expect
    .poll(() => page.evaluate(() => document.querySelector("dialog[open]")!.getAnimations({ subtree: true }).filter((a) => a.playState === "running").length), { timeout: 10_000 })
    .toBe(0);
  const k = await dialog(page).locator("[data-selected]").first().getAttribute("data-index");
  return Number(k);
}

/** Every frame from the open on has the slide `k` mounted where it rests once the open has settled. */
function expectInPlace(frames: Frame[], k: number) {
  expect(frames.length, "the recorder saw the open dialog").toBeGreaterThan(3);
  const rest = frames.at(-1)!.offs[String(k)];
  expect(rest, `slide ${k} is mounted at rest`).not.toBeUndefined();
  const off = frames.filter((f) => !(String(k) in f.offs) || Math.abs(f.offs[String(k)] - rest) > 2);
  expect(
    off.map((f) => ({ scrollLeft: f.scrollLeft, k: f.offs[String(k)] ?? "not mounted", w: f.w })),
    `frames with slide ${k} away from its resting place (${rest}px from the scroller's centre), of ${frames.length}`,
  ).toEqual([]);
}

async function pressAndCheck(page: Page, press: () => Promise<void>) {
  await record(page);
  await press();
  const k = await settledIndex(page);
  expect(k, "a non-first slide").toBeGreaterThan(0);
  expectInPlace(await readFrames<Frame>(page, FRAMES), k);
  return k;
}

test.describe("a carousel opens at its slide in place", () => {
  test("the photo wall, grid layout: a tile pressed in the middle opens with its slide in place on every frame", async ({ page }) => {
    await page.setViewportSize({ width: 1100, height: 900 });
    await record(page);
    await gotoHydrated(page, WALL_URL, GOTO);
    const grid = demoFrame(page, WALL).getByRole("grid");
    await grid.scrollIntoViewIfNeeded();
    const tile = grid.locator("[role=img]:has([data-photo-img])").nth(3);
    await tile.scrollIntoViewIfNeeded();
    await tile.click();
    const k = await settledIndex(page);
    expect(k, "a non-first slide").toBeGreaterThan(0);
    expectInPlace(await readFrames<Frame>(page, FRAMES), k);
  });

  test("the photo wall, justified layout: the same", async ({ page }) => {
    await page.setViewportSize({ width: 1100, height: 900 });
    await record(page);
    await gotoHydrated(page, WALL_URL, GOTO);
    await demoFrame(page, WALL).getByRole("grid").scrollIntoViewIfNeeded();
    await demoRole(page, "button", JUSTIFIED_TOGGLE, WALL).click();
    const justified = demoFrame(page, WALL).locator('[data-virtual-grid="justified"]');
    await expect(justified.locator("[data-grid-index]").first()).toBeVisible();
    const tile = justified.locator('[data-grid-index="3"]');
    await tile.scrollIntoViewIfNeeded();
    await tile.click();
    const k = await settledIndex(page);
    expect(k, "a non-first slide").toBeGreaterThan(0);
    expectInPlace(await readFrames<Frame>(page, FRAMES), k);
  });

  for (const thumb of [1, 4]) {
    test(`the Lightbox demo: thumbnail ${thumb} opens with its slide in place on every frame`, async ({ page }) => {
      await pressAndCheck(page, async () => {
        await gotoHydrated(page, LIGHTBOX_URL, GOTO);
        const t = demoFrame(page).locator(`[data-lightbox-thumb="${thumb}"]`);
        await t.scrollIntoViewIfNeeded();
        await t.click();
      });
    });
  }
});

test.describe("use_carousel_positioned", () => {
  test("is false at the mount, true once the scroller rests at the selected slide, and never false again", async ({ page }) => {
    await record(page);
    await gotoHydrated(page, LIGHTBOX_URL, GOTO);
    const t = demoFrame(page).locator('[data-lightbox-thumb="4"]');
    await t.scrollIntoViewIfNeeded();
    await t.click();
    const k = await settledIndex(page);
    const tasks = await readFrames<Frame>(page, TASKS);
    const states = tasks.map((f) => f.positioned);
    expect(states[0], "the first state of the mounted carousel").toBe("false");
    expect(states.at(-1), "the state once the open has settled").toBe("true");
    const firstTrue = states.indexOf("true");
    expect(states.slice(firstTrue).every((s) => s === "true"), "never false again").toBe(true);
    // true means in place: every state from then on has the selected slide where it rests.
    const rest = tasks.at(-1)!.offs[String(k)];
    for (const f of tasks.slice(firstTrue)) expect(Math.abs((f.offs[String(k)] ?? Infinity) - rest)).toBeLessThanOrEqual(2);
  });
});
