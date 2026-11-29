import { test, expect } from "./fixtures";
import type { Locator, Page } from "@playwright/test";
import { BASE_URL } from "./base-url";
import { demoFrame, demoRole } from "./demo-frame";
import { gotoHydrated } from "./hydration";
import { pageMetrics } from "./viewport-box";
import { installFrameRecorder, readFrames } from "./frame-recorder";

// VirtualGrid page, `photo_wall` demo: a wall of 90,000 mixed-aspect photos, with a Grid / Justified layout toggle:
// uniform cells of the two-axis VirtualGrid (contain/cover switch), or VirtualJustifiedGrid over the same photos on a
// canvas wide enough to scroll both ways. Drag-to-pan, a minimap, a random jump and a Lightbox over all 90,000 photos work in both.
// Controls are found by role, position and data attributes, never by demo copy (row 220).

const PAGE_URL = `${BASE_URL}/component/virtual_grid/`;
const VARIANT = "photo_wall";
const MAX_TILES = 400;
// photo_wall demo, button order: the layout toggle's Grid and Justified items, then "jump to random photo".
const GRID_TOGGLE = 0;
const JUSTIFIED_TOGGLE = 1;
const JUMP = 2;

const wall = (page: Page) => demoFrame(page, VARIANT).getByRole("grid");
const tiles = (grid: Locator) => grid.locator("[data-grid-cell]");
const counter = (page: Page) => demoFrame(page, VARIANT).locator("[data-photo-wall-count]");
const minimap = (page: Page) => demoFrame(page, VARIANT).locator("[data-photo-wall-minimap]");
const scrollOf = (grid: Locator) =>
  grid.evaluate((el) => ({ left: Math.abs(el.scrollLeft), top: el.scrollTop }));
const counted = async (page: Page) => Number((await counter(page).innerText()).match(/^(\d+)/)![1]);

async function open(page: Page) {
  await page.setViewportSize({ width: 1100, height: 900 });
  await gotoHydrated(page, PAGE_URL);
  const grid = wall(page);
  await grid.scrollIntoViewIfNeeded();
  await expect(tiles(grid).first()).toBeVisible();
  return grid;
}

test.describe("virtual_grid photo_wall", () => {
  test("mounts a small window of 90,000 cells and reports it", async ({ page }) => {
    const grid = await open(page);
    await expect(grid).toHaveAttribute("aria-rowcount", "300");
    await expect(grid).toHaveAttribute("aria-colcount", "300");
    const n = await tiles(grid).count();
    expect(n).toBeGreaterThan(10);
    expect(n).toBeLessThan(MAX_TILES);
    await expect(counter(page)).toContainText("90,000");
    await expect.poll(() => counted(page)).toBe(n);
  });

  test("cells keep identical boxes while the photos differ in aspect; the switch changes the fit", async ({ page }) => {
    const grid = await open(page);
    const boxes = await tiles(grid).evaluateAll((els) => [...new Set(els.map((e) => `${e.clientWidth}x${e.clientHeight}`))]);
    expect(boxes).toHaveLength(1);
    const ratios = await grid.locator("[data-photo-img]").evaluateAll((els) => [...new Set(els.map((e) => e.getAttribute("data-photo-img")))]);
    expect(ratios.length).toBeGreaterThanOrEqual(4);
    const img = grid.locator("[data-photo-img]").first();
    const fit = () => img.evaluate((el) => getComputedStyle(el).objectFit);
    expect(await fit()).toBe("contain");
    // photo_wall demo: the first switch crops photos to fill their cells
    await demoRole(page, "switch", 0, VARIANT).click();
    await expect.poll(fit).toBe("cover");
    const after = await tiles(grid).evaluateAll((els) => [...new Set(els.map((e) => `${e.clientWidth}x${e.clientHeight}`))]);
    expect(after).toEqual(boxes);
    await demoRole(page, "switch", 0, VARIANT).click();
    await expect.poll(fit).toBe("contain");
  });

  test("scrolling right and down mounts far cells on both axes", async ({ page }) => {
    const grid = await open(page);
    await grid.evaluate((el) => {
      el.scrollLeft = 128 * 200;
      el.scrollTop = 128 * 150;
    });
    await expect(grid.locator('[data-grid-cell="150:200"]')).toBeAttached();
    // (0:0 would stay mounted as the grid's tab stop; 0:1 is not)
    await expect(grid.locator('[data-grid-cell="0:1"]')).toHaveCount(0);
    expect(await tiles(grid).count()).toBeLessThan(MAX_TILES);
    await expect.poll(async () => (await counted(page)) === (await tiles(grid).count())).toBe(true);
    const box = demoFrame(page, VARIANT).locator("[data-photo-wall-viewport]");
    await expect.poll(() => box.evaluate((el) => parseFloat(getComputedStyle(el).top))).toBeGreaterThan(20);
  });

  test("dragging pans both axes; a drag is not a click, a still press is", async ({ page }) => {
    const grid = await open(page);
    const box = (await grid.boundingBox())!;
    const x = box.x + box.width / 2;
    const y = box.y + 200;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x - 150, y - 90, { steps: 8 });
    await page.mouse.up();
    const after = await scrollOf(grid);
    expect(after.left).toBeGreaterThan(100);
    expect(after.top).toBeGreaterThan(60);
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await page.mouse.click(x, y);
    await expect(page.getByRole("dialog")).toBeVisible();
  });

  test("the minimap jumps to a spot of the wall", async ({ page }) => {
    const grid = await open(page);
    const m = (await minimap(page).boundingBox())!;
    await page.mouse.click(m.x + m.width * 0.75, m.y + m.height * 0.5);
    const at = await scrollOf(grid);
    const total = await grid.evaluate((el) => ({ w: el.scrollWidth, h: el.scrollHeight }));
    expect(at.left).toBeGreaterThan(total.w * 0.5);
    expect(at.top).toBeGreaterThan(total.h * 0.3);
    await expect(tiles(grid).first()).toBeAttached();
    expect(await tiles(grid).count()).toBeLessThan(MAX_TILES);
  });

  test("jump to random photo focuses a rendered cell", async ({ page }) => {
    const grid = await open(page);
    await demoRole(page, "button", JUMP, VARIANT).click();
    await expect
      .poll(() => page.evaluate(() => document.activeElement?.getAttribute("data-grid-cell") ?? null))
      .not.toBeNull();
    const key = await page.evaluate(() => document.activeElement!.getAttribute("data-grid-cell")!);
    await expect(grid.locator(`[data-grid-cell="${key}"]`)).toBeFocused();
    expect(await tiles(grid).count()).toBeLessThan(MAX_TILES);
  });

  test("Enter on a cell opens the photo at its real aspect ratio", async ({ page }) => {
    const grid = await open(page);
    await grid.locator('[data-grid-cell="0:0"]').focus();
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("Enter");
    const dialog = page.getByRole("dialog");
    await expect(dialog).toBeVisible();
    const preview = dialog.locator("[data-selected] [data-photo-preview]");
    await expect(preview).toBeVisible();
    const [w, h] = (await preview.getAttribute("data-photo-preview"))!.split(":").map(Number);
    await expect
      .poll(() => preview.evaluate((el) => el.clientWidth / el.clientHeight))
      .toBeCloseTo(w / h, 1);
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
  });

  test("mobile width: the wall scrolls, the page does not", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 800 });
    await gotoHydrated(page, PAGE_URL);
    const grid = wall(page);
    await grid.scrollIntoViewIfNeeded();
    await expect(tiles(grid).first()).toBeVisible();
    const { sidewaysOverflow: overflow } = await pageMetrics(page);
    expect(overflow).toBeLessThanOrEqual(0);
    await expect(minimap(page)).toBeVisible();
  });

  test("mirrors in RTL: the inline-start scroll offset windows columns and ArrowLeft moves on", async ({ page }) => {
    const grid = await open(page);
    await page.locator("#dx-direction-toggle").click();
    await expect(demoFrame(page, VARIANT)).toHaveAttribute("dir", "rtl");
    await grid.evaluate((el) => (el.scrollLeft = -128 * 100));
    await expect(grid.locator('[data-grid-cell="0:100"]')).toBeAttached();
    expect(await tiles(grid).count()).toBeLessThan(MAX_TILES);
    await grid.locator('[data-grid-cell="0:100"]').focus();
    await page.keyboard.press("ArrowLeft");
    await expect(grid.locator('[data-grid-cell="0:101"]')).toBeFocused();
  });
  test("the photos fill their cells: each image's intrinsic ratio is its photo's, on a thin mat", async ({ page }) => {
    const grid = await open(page);
    const fills = await grid.locator("[data-photo-img]").evaluateAll((els) =>
      els.slice(0, 40).map((img) => {
        const [w, h] = img.getAttribute("data-photo-img")!.split(":").map(Number);
        const i = img as HTMLImageElement;
        const cell = img.closest("[data-grid-cell]")!.getBoundingClientRect();
        // object-fit: contain draws the photo at its natural ratio inside the img box.
        const box = img.getBoundingClientRect();
        const ratio = i.naturalWidth / i.naturalHeight;
        const drawnLong = Math.max(Math.min(box.width, box.height * ratio), Math.min(box.height, box.width / ratio));
        return { natural: ratio, want: w / h, fill: drawnLong / cell.height, complete: i.complete };
      }),
    );
    expect(fills.length).toBeGreaterThan(10);
    for (const f of fills) {
      expect(f.complete).toBe(true);
      expect(Math.abs(f.natural / f.want - 1)).toBeLessThan(0.01);
      expect(f.fill).toBeGreaterThan(0.85);
      expect(f.fill).toBeLessThanOrEqual(1);
    }
  });

  test("the layout toggle switches to justified rows over the same photos, and back", async ({ page }) => {
    const grid = await open(page);
    await demoRole(page, "button", JUSTIFIED_TOGGLE, VARIANT).click();
    await expect(wall(page)).toHaveAttribute("data-virtual-grid", "justified");
    const justified = wall(page);
    await expect(justified).toHaveAttribute("data-justified-axes", "both");
    await expect(tiles(justified).first()).toBeVisible();
    // The contain/cover switch belongs to the grid layout.
    await expect(demoFrame(page, VARIANT).getByRole("switch")).toHaveCount(0);
    const n = await tiles(justified).count();
    expect(n).toBeGreaterThan(10);
    expect(n).toBeLessThan(MAX_TILES);
    await expect.poll(() => counted(page)).toBe(n);
    // Every tile IS its photo's aspect (no mat, nothing cropped).
    const aspects = await justified.locator("[data-photo-img]").evaluateAll((els) =>
      els.map((img) => {
        const [w, h] = img.getAttribute("data-photo-img")!.split(":").map(Number);
        const r = img.closest("[data-grid-cell]")!.getBoundingClientRect();
        return r.width / r.height / (w / h);
      }),
    );
    for (const a of aspects) expect(Math.abs(a - 1)).toBeLessThan(0.01);
    // Both axes scroll and window; the counter and the minimap follow.
    await justified.evaluate((el) => {
      el.scrollLeft = el.scrollWidth * 0.6;
      el.scrollTop = el.scrollHeight * 0.6;
    });
    await expect.poll(async () => {
      const idx = await tiles(justified).evaluateAll((els) => els.map((e) => Number(e.getAttribute("data-grid-index"))));
      return Math.max(...idx);
    }).toBeGreaterThan(40_000);
    expect(await tiles(justified).count()).toBeLessThan(MAX_TILES);
    await expect.poll(async () => (await counted(page)) === (await tiles(justified).count())).toBe(true);
    const box = demoFrame(page, VARIANT).locator("[data-photo-wall-viewport]");
    await expect.poll(() => box.evaluate((el) => parseFloat(getComputedStyle(el).top))).toBeGreaterThan(30);
    // The minimap moves the justified wall too.
    const m = (await minimap(page).boundingBox())!;
    await page.mouse.click(m.x + m.width * 0.2, m.y + m.height * 0.2);
    await expect.poll(async () => (await scrollOf(justified)).top).toBeLessThan(
      await justified.evaluate((el) => el.scrollHeight * 0.4),
    );
    // Back to the grid.
    await demoRole(page, "button", GRID_TOGGLE, VARIANT).click();
    await expect(wall(page)).toHaveAttribute("aria-colcount", "300");
    await expect(demoFrame(page, VARIANT).getByRole("switch")).toHaveCount(1);
    await expect(tiles(grid).first()).toBeVisible();
  });

  test("justified: drag pans, a still press opens the photo, jump focuses it, Enter opens it", async ({ page }) => {
    await open(page);
    await demoRole(page, "button", JUSTIFIED_TOGGLE, VARIANT).click();
    const justified = wall(page);
    await expect(justified).toHaveAttribute("data-virtual-grid", "justified");
    await expect(tiles(justified).first()).toBeVisible();
    await justified.evaluate((el) => {
      el.scrollLeft = 2000;
      el.scrollTop = 2000;
    });
    const b = (await justified.boundingBox())!;
    const x = b.x + b.width / 2;
    const y = b.y + 200;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x - 150, y - 90, { steps: 8 });
    await page.mouse.up();
    const after = await scrollOf(justified);
    expect(after.left).toBeGreaterThan(2100);
    expect(after.top).toBeGreaterThan(2060);
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await page.mouse.click(x, y);
    await expect(page.getByRole("dialog")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);

    await demoRole(page, "button", JUMP, VARIANT).click();
    await expect
      .poll(() => page.evaluate(() => document.activeElement?.closest('[data-virtual-grid="justified"]') != null && document.activeElement?.hasAttribute("data-grid-index")))
      .toBe(true);
    const focused = await page.evaluate(() => document.activeElement!.getAttribute("data-grid-index")!);
    await expect(justified.locator(`[data-grid-index="${focused}"]`)).toBeInViewport();
    expect(await tiles(justified).count()).toBeLessThan(MAX_TILES);
    await page.keyboard.press("Enter");
    const dialog = page.getByRole("dialog");
    await expect(dialog).toBeVisible();
    await expect(dialog.locator("[data-selected] [data-photo-preview]")).toBeVisible();
    await page.keyboard.press("Escape");
  });
});

// The lightbox over the wall (backlog row 543): it pages through all 90,000 photos, the shown slide grows out of the
// pressed tile, and the close shrinks it into the tile of the photo shown.
type Box = { cx: number; cy: number; w: number };
type LightboxFrame = { dlg: boolean; m: Box | null; pose: boolean; ta: number };
const FRAMES = "__photoWallFrames";
const lightbox = (page: Page) => page.locator("dialog[open]");
const lightboxCounter = (page: Page) => lightbox(page).locator("[data-slot=lightbox-counter]");
const nextSlide = (page: Page) => lightbox(page).getByRole("button", { name: "Next slide" });
const distance = (a: Box, b: Box) => Math.hypot(a.cx - b.cx, a.cy - b.cy);

async function recordLightbox(page: Page) {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await installFrameRecorder(page, FRAMES, () => {
    if (document.readyState === "loading") return null;
    const media = document.querySelector<HTMLElement>("dialog[open] [data-selected] [data-dx-lightbox-media]");
    let m: { cx: number; cy: number; w: number } | null = null;
    if (media) {
      const r = media.getBoundingClientRect();
      m = { cx: r.x + r.width / 2, cy: r.y + r.height / 2, w: r.width };
    }
    return {
      dlg: !!document.querySelector("dialog[open]"),
      m,
      pose: !!media?.hasAttribute("data-dx-lightbox-pose"),
      ta: media
        ? document.getAnimations().filter((a) => {
            const t = a as CSSTransition;
            return (a.effect as KeyframeEffect | null)?.target === media && /^(translate|scale)$/.test(t.transitionProperty ?? "") && a.playState === "running";
          }).length
        : 0,
    } as LightboxFrame;
  });
}

const lightboxFrames = (page: Page) => readFrames<LightboxFrame>(page, FRAMES);

/** The photo `index`'s tile image in the wall, as a rect, or null while its tile is not mounted. */
const tileRect = (page: Page, tile: string): Promise<Box | null> =>
  page.evaluate((selector) => {
    const el = document.querySelector(`${selector} [data-photo-img]`);
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { cx: r.x + r.width / 2, cy: r.y + r.height / 2, w: r.width };
  }, tile);

async function closed(page: Page) {
  await expect.poll(async () => (await lightboxFrames(page)).at(-1)?.dlg, { timeout: 10_000 }).toBe(false);
}

test.describe("photo_wall lightbox", () => {
  test("Enter opens the lightbox on the active photo and the arrow keys page through the 90,000", async ({ page }) => {
    const grid = await open(page);
    await grid.locator('[data-grid-cell="0:0"]').focus();
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("Enter");
    await expect(lightbox(page)).toBeVisible();
    await expect(lightboxCounter(page)).toHaveText(/^2 \/ 90.000$/);
    await expect(lightbox(page).locator("[data-slot=lightbox-caption]")).toContainText("Photo 2");
    await expect(lightbox(page).locator("[data-dx-lightbox-carousel] .dx-carousel-content")).toBeFocused();
    await page.keyboard.press("ArrowRight");
    await expect(lightboxCounter(page)).toHaveText(/^3 \/ 90.000$/);
    await expect(lightbox(page).locator("[data-slot=lightbox-caption]")).toContainText("Photo 3");
    expect(await lightbox(page).locator("[data-slot=carousel-viewport] [data-index]").count()).toBeLessThanOrEqual(21);
    await page.keyboard.press("Escape");
    await expect(lightbox(page)).toHaveCount(0);
  });

  test("the grid layout: closing shrinks the photo into the tile of the photo shown", async ({ page }) => {
    await recordLightbox(page);
    const grid = await open(page);
    await grid.locator('[data-grid-cell="0:1"]').click();
    await expect(lightboxCounter(page)).toHaveText(/^2 \/ 90.000$/);
    for (let i = 0; i < 3; i++) await nextSlide(page).click();
    await expect(lightboxCounter(page)).toHaveText(/^5 \/ 90.000$/);
    // The wall behind the lightbox follows the slide: the tile of the photo shown is mounted, and the tiles sit where they will be at the close.
    await expect(grid.locator('[data-grid-cell="0:4"]')).toHaveCount(1);
    await page.waitForTimeout(900);
    const shown = (await tileRect(page, '[data-grid-cell="0:4"]'))!;
    const opened = (await tileRect(page, '[data-grid-cell="0:1"]'))!;
    const rest = (await lightboxFrames(page)).at(-1)!.m!;
    const from = (await lightboxFrames(page)).length;
    await page.keyboard.press("Escape");
    await closed(page);
    const closing = (await lightboxFrames(page)).slice(from).filter((f) => f.dlg && f.m);
    expect(closing.some((f) => f.ta > 0), "no transition ran while closing").toBe(true);
    const last = closing.at(-1)!.m!;
    expect(distance(shown, last), "the last closing frame is at the tile of the photo shown").toBeLessThan(distance(shown, rest) * 0.12 + 3);
    if (opened) expect(distance(shown, last)).toBeLessThan(distance(opened, last));
    // The tiles show again.
    await expect(grid.locator('[data-grid-cell="0:4"] [data-photo-img]')).toHaveCSS("visibility", "visible");
  });

  test("the grid layout: a tile scrolled out of the window exits plainly, with no flight to its stale place", async ({ page }) => {
    await recordLightbox(page);
    const grid = await open(page);
    await grid.locator('[data-grid-cell="0:1"]').click();
    await expect(lightboxCounter(page)).toHaveText(/^2 \/ 90.000$/);
    await nextSlide(page).click();
    await expect(lightboxCounter(page)).toHaveText(/^3 \/ 90.000$/);
    await expect(grid.locator('[data-grid-cell="0:2"]')).toHaveCount(1);
    await page.waitForTimeout(900);
    const stale = (await tileRect(page, '[data-grid-cell="0:2"]'))!;
    await grid.evaluate((el) => {
      el.scrollLeft = 20000;
      el.scrollTop = 6000;
    });
    await expect(grid.locator('[data-grid-cell="0:2"]')).toHaveCount(0);
    const rest = (await lightboxFrames(page)).at(-1)!.m!;
    const from = (await lightboxFrames(page)).length;
    await page.keyboard.press("Escape");
    await closed(page);
    const closing = (await lightboxFrames(page)).slice(from).filter((f) => f.dlg && f.m);
    const travel = distance(stale, rest);
    expect(travel).toBeGreaterThan(40);
    const nearest = Math.min(...closing.map((f) => distance(stale, f.m!)));
    expect(nearest, `the media came within ${nearest}px of the stale rect (travel ${travel})`).toBeGreaterThan(travel * 0.85);
  });

  test("the justified layout: the wall follows the slide and the close lands on the tile of the photo shown", async ({ page }) => {
    await recordLightbox(page);
    const grid = await open(page);
    await demoRole(page, "button", JUSTIFIED_TOGGLE, VARIANT).click();
    const justified = demoFrame(page, VARIANT).locator('[data-virtual-grid="justified"]');
    await expect(justified).toBeVisible();
    await expect(justified.locator("[data-grid-index]").first()).toBeVisible();
    await justified.locator('[data-grid-index="0"]').click();
    await expect(lightboxCounter(page)).toHaveText(/^1 \/ 90.000$/);
    await nextSlide(page).click();
    await nextSlide(page).click();
    await expect(lightboxCounter(page)).toHaveText(/^3 \/ 90.000$/);
    await page.waitForTimeout(700);
    const shown = await expect.poll(() => tileRect(page, '[data-grid-index="2"]')).not.toBeNull().then(() => tileRect(page, '[data-grid-index="2"]'));
    const rest = (await lightboxFrames(page)).at(-1)!.m!;
    const from = (await lightboxFrames(page)).length;
    await page.keyboard.press("Escape");
    await closed(page);
    const closing = (await lightboxFrames(page)).slice(from).filter((f) => f.dlg && f.m);
    const last = closing.at(-1)!.m!;
    expect(distance(shown!, last)).toBeLessThan(distance(shown!, rest) * 0.12 + 3);
    void grid;
  });
});

