import { test, expect } from "./fixtures";
import type { Locator, Page } from "@playwright/test";
import { BASE_URL } from "./base-url";
import { gotoHydrated } from "./hydration";
import { demoFrame } from "./demo-frame";

/**
 * The Lightbox component (backlog row 543, version 1): a Dialog around a Carousel with a counter, an optional caption and
 * the optional fly-in (row 546, whose per-frame cases are `flight.spec.ts`).
 *
 * Three demos: `main` (a gallery of eight thumbnails, fly-in on), `cards` (items that are not images, no fly-in) and `many`
 * (90,000 numbered items). The paging, key, focus and gesture cases do not depend on timing.
 */

const GOTO = { timeout: 20 * 60 * 1000 };
const URL = `${BASE_URL}/component/lightbox/`;

const dialog = (page: Page) => page.locator("dialog[open]");
const counter = (page: Page) => dialog(page).locator("[data-slot=lightbox-counter]");
const caption = (page: Page) => dialog(page).locator("[data-slot=lightbox-caption]");
const thumb = (page: Page, i: number) => demoFrame(page).locator(`[data-lightbox-thumb="${i}"]`);
const next = (page: Page) => dialog(page).getByRole("button", { name: "Next slide" });
const previous = (page: Page) => dialog(page).getByRole("button", { name: "Previous slide" });
/** The grouped counter text with the thousands separators removed: "3 / 90000". */
const plain = async (loc: Locator) => ((await loc.textContent()) ?? "").replace(/[\s ]/g, "");

async function openPage(page: Page, reducedMotion: "no-preference" | "reduce" = "no-preference") {
  await page.emulateMedia({ reducedMotion });
  await gotoHydrated(page, URL, GOTO);
  await demoFrame(page).scrollIntoViewIfNeeded();
}

/** Waits until no view transition runs: the page takes no pointer input while the fly-in flies (row 546). */
async function landed(page: Page) {
  await expect.poll(() => page.evaluate(() => document.documentElement.matches(":active-view-transition"))).toBe(false);
}

async function openGallery(page: Page, at = 0, how: "pointer" | "keyboard" = "pointer") {
  const t = thumb(page, at);
  await landed(page);
  await t.scrollIntoViewIfNeeded();
  if (how === "pointer") await t.click();
  else {
    await t.focus();
    await page.keyboard.press("Enter");
  }
  await expect(dialog(page)).toBeVisible();
  await expect(counter(page)).toHaveText(new RegExp(`^${at + 1} / 8$`));
  await landed(page);
}

test.describe("lightbox paging", () => {
  test("opens on the pressed item with its counter and caption", async ({ page }) => {
    await openPage(page);
    await openGallery(page, 2);
    await expect(caption(page)).toHaveText("Ridge, photo 3");
    await expect(dialog(page).locator("[data-selected] img")).toHaveAttribute("alt", "Ridge, photo 3");
  });

  test("the previous and next buttons step the slide, the counter and the caption", async ({ page }) => {
    await openPage(page);
    await openGallery(page, 0);
    await expect(previous(page)).toBeDisabled();
    await next(page).click();
    await expect(counter(page)).toHaveText("2 / 8");
    await expect(caption(page)).toHaveText("Harbour, photo 2");
    await next(page).click();
    await expect(counter(page)).toHaveText("3 / 8");
    await previous(page).click();
    await expect(counter(page)).toHaveText("2 / 8");
    await expect(caption(page)).toHaveText("Harbour, photo 2");
  });

  test("a keyboard open lands on the carousel: the arrow keys page and Escape still closes", async ({ page }) => {
    await openPage(page);
    await openGallery(page, 0, "keyboard");
    await expect(dialog(page).locator("[data-dx-lightbox-carousel] .dx-carousel-content")).toBeFocused();
    await page.keyboard.press("ArrowRight");
    await expect(counter(page)).toHaveText("2 / 8");
    await page.keyboard.press("ArrowRight");
    await expect(counter(page)).toHaveText("3 / 8");
    await page.keyboard.press("ArrowLeft");
    await expect(counter(page)).toHaveText("2 / 8");
    await page.keyboard.press("Escape");
    await expect(dialog(page)).toHaveCount(0);
    await expect(page.getByRole("dialog")).toHaveCount(0);
  });

  test("Tab stays inside the dialog", async ({ page }) => {
    await openPage(page);
    await openGallery(page, 1, "keyboard");
    // The native modal's trap parks focus on <body> for one stop after the last control before it wraps to the first
    // (dialog.spec.ts); focus is never on the page behind.
    const where = () =>
      page.evaluate(() => (document.activeElement === document.body ? "body" : document.activeElement?.closest("dialog[open]") ? "dialog" : "page"));
    const seen = new Set<string>();
    for (let i = 0; i < 10; i++) {
      await page.keyboard.press("Tab");
      const at = await where();
      expect(at, `Tab ${i + 1} left the dialog`).not.toBe("page");
      seen.add(at);
    }
    expect(seen.has("dialog")).toBe(true);
    for (let i = 0; i < 6; i++) {
      await page.keyboard.press("Shift+Tab");
      expect(await where(), `Shift+Tab ${i + 1} left the dialog`).not.toBe("page");
    }
    // The cycle returns to the carousel, where the arrow keys page.
    await page.keyboard.press("Escape");
    await expect(dialog(page)).toHaveCount(0);
  });

  test("the corner button and a press on the backdrop close it", async ({ page }) => {
    await openPage(page);
    await openGallery(page, 0);
    await dialog(page).getByRole("button", { name: "Close" }).click();
    await expect(dialog(page)).toHaveCount(0);
    await openGallery(page, 0);
    await page.mouse.click(4, 4);
    await expect(dialog(page)).toHaveCount(0);
  });

  test("a mouse drag on the slide pages the carousel", async ({ page }) => {
    await openPage(page);
    await openGallery(page, 0);
    const box = (await dialog(page).locator("[data-selected]").boundingBox())!;
    const y = box.y + box.height / 2;
    await page.mouse.move(box.x + box.width * 0.8, y);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * 0.2, y, { steps: 10 });
    await page.mouse.up();
    await expect(counter(page)).toHaveText("2 / 8");
  });

  test.describe("touch", () => {
    test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

    test("a swipe pages the carousel", async ({ page }) => {
      await openPage(page);
      await openGallery(page, 0);
      const box = (await dialog(page).locator("[data-selected]").boundingBox())!;
      const y = box.y + box.height / 2;
      const x0 = box.x + box.width * 0.85;
      const cdp = await page.context().newCDPSession(page);
      const touch = (type: string, x: number) =>
        cdp.send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x, y, id: 1 }] });
      await touch("touchStart", x0);
      for (let s = 1; s <= 10; s++) {
        await touch("touchMove", x0 - (box.width * 0.7 * s) / 10);
        await page.waitForTimeout(16);
      }
      await touch("touchEnd", x0);
      await expect(counter(page)).toHaveText("2 / 8");
    });
  });
});

test.describe("items that are not images", () => {
  test("the card list pages and captions every card", async ({ page }) => {
    await openPage(page);
    const frame = demoFrame(page, "cards");
    await frame.scrollIntoViewIfNeeded();
    await frame.getByRole("button").nth(1).click();
    await expect(dialog(page)).toBeVisible();
    await expect(counter(page)).toHaveText("2 / 4");
    await expect(caption(page)).toHaveText("2: Items");
    await expect(dialog(page).locator("[data-selected] [data-slot=card]")).toBeVisible();
    await next(page).click();
    await expect(caption(page)).toHaveText("3: Paging");
    await expect(dialog(page).locator("[data-dx-flight-target]")).toHaveCount(0);
    await page.keyboard.press("Escape");
    await expect(dialog(page)).toHaveCount(0);
  });
});

test.describe("ninety thousand items", () => {
  const mounted = (page: Page) => dialog(page).locator("[data-slot=carousel-viewport] [data-index]").count();

  for (const [name, button, text] of [
    ["the first", 0, "1/90000"],
    ["the middle", 1, "45001/90000"],
    ["the last", 2, "90000/90000"],
  ] as const) {
    test(`opens on ${name} item with about 21 slides mounted`, async ({ page }) => {
      await openPage(page);
      const frame = demoFrame(page, "many");
      await frame.scrollIntoViewIfNeeded();
      await frame.getByRole("button").nth(button).click();
      await expect(dialog(page)).toBeVisible();
      await expect.poll(() => plain(counter(page))).toBe(text);
      await expect.poll(() => mounted(page), { timeout: 15_000 }).toBeLessThanOrEqual(21);
      expect(await mounted(page)).toBeGreaterThan(1);
      // The slide shown is the item asked for, whatever the window holds.
      const want = text.split("/")[0];
      await expect(dialog(page).locator("[data-selected] [data-lightbox-number]")).toHaveAttribute("data-lightbox-number", want);
      await page.keyboard.press("Escape");
      await expect(dialog(page)).toHaveCount(0);
    });
  }

  test("paging forward from the middle moves the counter and keeps the window small", async ({ page }) => {
    await openPage(page);
    const frame = demoFrame(page, "many");
    await frame.scrollIntoViewIfNeeded();
    await frame.getByRole("button").nth(1).click();
    await expect.poll(() => plain(counter(page))).toBe("45001/90000");
    await next(page).click();
    await expect.poll(() => plain(counter(page))).toBe("45002/90000");
    await page.keyboard.press("ArrowLeft");
    await expect.poll(() => plain(counter(page))).toBe("45001/90000");
    expect(await mounted(page)).toBeLessThanOrEqual(21);
  });
});
