import { test, expect } from "./fixtures";
import type { Page } from "@playwright/test";
import { BASE_URL } from "./base-url";
import { gotoHydrated } from "./hydration";
import { demoFrame, demoRole } from "./demo-frame";
import { installFrameRecorder, readFrames } from "./frame-recorder";

/**
 * The dialog's lightbox fly-in (backlog row 535): the clicked item appears to grow into the dialog's media and shrinks back.
 *
 * `DialogMedia` reads the registered source's rect and its own on the dialog's first frame (`data-entering`) and writes
 * the inverted pose; the stylesheet transitions `translate` and `scale` from that pose to identity at `data-open` and back
 * at `data-closed`. The cases watch the frames the page paints (`installFrameRecorder`), never a duration: the
 * media's first `data-open` frame sits at the item's rect and the settled frame at rest; the close ends at the item; a
 * source that is gone at close sends nothing to a stale rect; reduced motion has no translate or scale on the media; a close
 * in the middle of the entry reverses the flight (no step, no overshoot) and the page never shows two images.
 */

const GOTO = { timeout: 20 * 60 * 1000 };
const URL = `${BASE_URL}/component/dialog/`;
const VARIANT = "lightbox";
const FRAMES = "__lightboxFrames";

type Box = { cx: number; cy: number; w: number };
type Frame = {
  /** A `dialog[open]` exists. */
  dlg: boolean;
  /** The dialog's state attribute. */
  st: "entering" | "open" | "closed" | "";
  /** The media's rect. */
  m: Box | null;
  /** The media carries a pose. */
  pose: boolean;
  /** The media's computed `translate`, `scale` and `transition-property`. */
  tr: string;
  sc: string;
  tp: string;
  /** The number of running transitions of `translate` or `scale` on the media. */
  ta: number;
  /** The source item's rect and whether it is visible. */
  src: (Box & { vis: boolean }) | null;
};

async function record(page: Page) {
  await installFrameRecorder(page, FRAMES, () => {
    if (document.readyState === "loading") return null;
    const box = (el: Element): { cx: number; cy: number; w: number } => {
      const r = el.getBoundingClientRect();
      return { cx: r.x + r.width / 2, cy: r.y + r.height / 2, w: r.width };
    };
    const dlg = document.querySelector<HTMLElement>("dialog[open]");
    const media = dlg?.querySelector<HTMLElement>("[data-dx-lightbox-media]") ?? null;
    const src = document.querySelector<HTMLElement>("[data-dx-lightbox-source]");
    const cs = media ? getComputedStyle(media) : null;
    return {
      dlg: !!dlg,
      st: dlg ? (dlg.hasAttribute("data-entering") ? "entering" : dlg.hasAttribute("data-open") ? "open" : "closed") : "",
      m: media ? box(media) : null,
      pose: !!media?.hasAttribute("data-dx-lightbox-pose"),
      tr: cs?.translate ?? "",
      sc: cs?.scale ?? "",
      tp: cs?.transitionProperty ?? "",
      ta: media
        ? document.getAnimations().filter((a) => {
            const t = a as CSSTransition;
            return (a.effect as KeyframeEffect | null)?.target === media && /^(translate|scale)$/.test(t.transitionProperty ?? "") && a.playState === "running";
          }).length
        : 0,
      src: src ? { ...box(src), vis: getComputedStyle(src).visibility !== "hidden" } : null,
    } as Frame;
  });
}

const frames = (page: Page) => readFrames<Frame>(page, FRAMES);
const dist = (a: Box, b: Box) => Math.hypot(a.cx - b.cx, a.cy - b.cy);

/** The thumbnail's rect before anything opens: the item the media flies from and to. */
async function itemRect(page: Page): Promise<Box> {
  return page.evaluate(() => {
    const r = document.querySelector("[data-dx-lightbox-source]")!.getBoundingClientRect();
    return { cx: r.x + r.width / 2, cy: r.y + r.height / 2, w: r.width };
  });
}

async function setup(page: Page, reducedMotion: "no-preference" | "reduce" = "no-preference") {
  await page.emulateMedia({ reducedMotion });
  await record(page);
  await gotoHydrated(page, URL, GOTO);
  const thumb = demoRole(page, "button", 0, VARIANT);
  await thumb.scrollIntoViewIfNeeded();
  return { thumb, item: await itemRect(page) };
}

/** Waits for the dialog to be open and its media at rest (the last frame is `data-open` with no travel left). */
async function settled(page: Page) {
  await expect
    .poll(async () => {
      const f = (await frames(page)).at(-1);
      return !!f && f.st === "open" && f.tr !== "" && /^(none|0px 0px)$/.test(f.tr) && f.sc === "none";
    }, { timeout: 10_000 })
    .toBe(true);
}

/** The frames since the index `from`. */
async function since(page: Page, from: number) {
  return (await frames(page)).slice(from);
}

for (const how of ["pointer", "keyboard"] as const) {
  test.describe(`open from the item (${how})`, () => {
    test("the media's first transition frame is at the item and its last at rest", async ({ page }) => {
      const { thumb, item } = await setup(page);
      if (how === "pointer") await thumb.click();
      else {
        await thumb.focus();
        await page.keyboard.press("Enter");
      }
      await settled(page);
      const all = (await frames(page)).filter((f) => f.dlg && f.m);
      const open = all.filter((f) => f.st === "open");
      const rest = open.at(-1)!.m!;
      const travel = dist(item, rest);
      expect(travel, "the media rests away from the item").toBeGreaterThan(40);
      // The pose is on the media before data-open, so the transition has a start.
      expect(all.some((f) => f.st === "entering" && f.pose), "no pose was placed on the entering frame").toBe(true);
      // The first frame of the transition: at the item (one frame of ease is a small step along the way).
      const first = open[0].m!;
      expect(dist(item, first), `the first open frame is ${dist(item, first)}px from the item (travel ${travel})`).toBeLessThan(travel * 0.25);
      expect(first.w, "the first open frame has the item's width").toBeLessThan(item.w + (rest.w - item.w) * 0.25);
      // The flight: the distance to the item never shrinks, and the last frame is at rest.
      const d = open.map((f) => dist(item, f.m!));
      expect(d.every((x, i) => i === 0 || x >= d[i - 1] - 0.5), `the media turned back: ${d.map((x) => x.toFixed(0))}`).toBe(true);
      expect(d.at(-1)!).toBeGreaterThan(travel * 0.97);
      // A flight, not a jump: the media has a running transition of `translate` or `scale` on a frame of the entry.
      expect(open.some((f) => f.ta > 0), "no transition of translate or scale ran on the media").toBe(true);
      // One image: while the media is up, the item is hidden.
      expect(all.filter((f) => f.pose && f.src?.vis), "the item and the media were both visible").toEqual([]);
    });
  });
}

test.describe("close back to the item", () => {
  test("the media shrinks into the item and the item shows again", async ({ page }) => {
    const { thumb, item } = await setup(page);
    await thumb.click();
    await settled(page);
    const rest = (await frames(page)).at(-1)!.m!;
    const from = (await frames(page)).length;
    await page.keyboard.press("Escape");
    await expect.poll(async () => (await frames(page)).at(-1)?.dlg, { timeout: 10_000 }).toBe(false);
    const closing = (await since(page, from)).filter((f) => f.dlg && f.m);
    const d = closing.map((f) => dist(item, f.m!));
    expect(d.every((x, i) => i === 0 || x <= d[i - 1] + 0.5), `the media turned back while closing: ${d.map((x) => x.toFixed(0))}`).toBe(true);
    expect(closing.some((f) => f.ta > 0), "no transition of translate or scale ran on the media while closing").toBe(true);
    const last = closing.at(-1)!.m!;
    expect(dist(item, last), "the last closing frame is at the item").toBeLessThan(dist(item, rest) * 0.1 + 2);
    expect(last.w).toBeLessThan(item.w + (rest.w - item.w) * 0.1);
    const after = (await frames(page)).at(-1)!;
    expect(after.src?.vis, "the item is visible again after the close").toBe(true);
    expect(closing.filter((f) => f.pose && f.src?.vis), "the item and the media were both visible").toEqual([]);
  });
});

test.describe("a source that is gone at close", () => {
  test("the exit is the plain fade, with no flight to the stale rect", async ({ page }) => {
    const { thumb, item } = await setup(page);
    await thumb.click();
    await settled(page);
    const rest = (await frames(page)).at(-1)!.m!;
    // The dialog's first button takes the thumbnail out of the page.
    await page.locator("dialog[open]").getByRole("button").first().click();
    await expect.poll(async () => (await frames(page)).at(-1)?.src, { timeout: 10_000 }).toBeNull();
    const from = (await frames(page)).length;
    await page.keyboard.press("Escape");
    await expect.poll(async () => (await frames(page)).at(-1)?.dlg, { timeout: 10_000 }).toBe(false);
    const closing = (await since(page, from)).filter((f) => f.dlg && f.m);
    const travel = dist(item, rest);
    const nearest = Math.min(...closing.map((f) => dist(item, f.m!)));
    expect(nearest, `the media came within ${nearest}px of the stale rect (travel ${travel})`).toBeGreaterThan(travel * 0.85);
    expect(closing.at(-1)!.pose, "the pose is cleared").toBe(false);
  });
});

test.describe("reduced motion", () => {
  test("the media has no translate, no scale and no transition on them", async ({ page }) => {
    const { thumb } = await setup(page, "reduce");
    await thumb.click();
    await settled(page);
    await page.keyboard.press("Escape");
    await expect.poll(async () => (await frames(page)).at(-1)?.dlg, { timeout: 10_000 }).toBe(false);
    const withMedia = (await frames(page)).filter((f) => f.dlg && f.m);
    expect(withMedia.length).toBeGreaterThan(0);
    for (const f of withMedia) {
      expect(f.tr, "translate").toMatch(/^(none|0px 0px)$/);
      expect(f.sc, "scale").toBe("none");
      expect(f.tp, "transition-property").not.toMatch(/translate|scale/);
    }
    const xs = withMedia.filter((f) => f.st === "open").map((f) => f.m!.cx);
    expect(Math.max(...xs) - Math.min(...xs), "the media moved").toBeLessThan(1);
  });
});

test.describe("rapid open and close", () => {
  test("a close in the middle of the entry reverses the flight, without a step, and shows one image", async ({ page }) => {
    const { thumb, item } = await setup(page);
    await thumb.click();
    await settled(page);
    const rest = (await frames(page)).at(-1)!.m!;
    const travel = dist(item, rest);
    await page.keyboard.press("Escape");
    await expect.poll(async () => (await frames(page)).at(-1)?.dlg, { timeout: 10_000 }).toBe(false);
    // Second round: open again and close when the media is half way.
    const from = (await frames(page)).length;
    await thumb.click();
    await expect
      .poll(async () => {
        const f = (await since(page, from)).filter((x) => x.st === "open" && x.m).at(-1);
        return f ? dist(item, f.m!) / travel : 0;
      }, { timeout: 10_000, intervals: [5] })
      .toBeGreaterThan(0.3);
    const at = (await frames(page)).length;
    await page.keyboard.press("Escape");
    await expect.poll(async () => (await frames(page)).at(-1)?.dlg, { timeout: 10_000 }).toBe(false);
    const all = await since(page, from);
    const reversing = (await since(page, at)).filter((f) => f.dlg && f.m);
    const d = reversing.map((f) => dist(item, f.m!) / travel);
    // No snap: the close finds the media on a running transition, carries it from where it is (the first closing frame is not
    // further from the item than the close found it) and never flies on away from that point.
    expect(reversing.some((f) => f.ta > 0), "no transition ran after the close").toBe(true);
    expect(d[0], `the first frame after the close is not where the close found the media: ${d.map((x) => x.toFixed(2))}`).toBeGreaterThan(0.03);
    expect(Math.max(...d), "the media kept flying away after the close").toBeLessThan(d[0] + 0.2);
    expect(d.at(-1)!, "the media ends at the item").toBeLessThan(0.25);
    // One image, in every frame of both rounds.
    expect(all.filter((f) => f.dlg && f.pose && f.src?.vis)).toEqual([]);
    expect((await frames(page)).at(-1)!.src?.vis).toBe(true);
    // The dialog unmounts its content a moment after the exit: one media at most, then none.
    await expect(demoFrame(page, VARIANT).locator("[data-dx-lightbox-media]")).toHaveCount(0);
  });
});

test.describe("the close targets the source the media has then", () => {
  test("a dialog opened with no source closes into the second thumbnail it is handed while open", async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "no-preference" });
    await record(page);
    await gotoHydrated(page, URL, GOTO);
    // lightbox demo, button order: the two thumbnails, then "Open without a thumbnail".
    const plain = demoRole(page, "button", 2, VARIANT);
    await plain.scrollIntoViewIfNeeded();
    const second = await page.evaluate(() => {
      const r = document.querySelectorAll("[data-dx-lightbox-source]")[1].getBoundingClientRect();
      return { cx: r.x + r.width / 2, cy: r.y + r.height / 2, w: r.width };
    });
    await plain.click();
    await expect(page.locator("dialog[open]")).toBeVisible();
    await settled(page);
    const opened = (await frames(page)).filter((f) => f.dlg && f.m);
    expect(opened.some((f) => f.pose), "a pose was placed although the media had no source").toBe(false);
    const rest = (await frames(page)).at(-1)!.m!;
    await page.locator('dialog[open] [data-lightbox-demo="to-second"]').click();
    const from = (await frames(page)).length;
    await page.keyboard.press("Escape");
    await expect.poll(async () => (await frames(page)).at(-1)?.dlg, { timeout: 10_000 }).toBe(false);
    const closing = (await since(page, from)).filter((f) => f.dlg && f.m);
    expect(closing.some((f) => f.pose), "no pose was placed on close").toBe(true);
    expect(closing.some((f) => f.ta > 0), "no transition of translate or scale ran while closing").toBe(true);
    const d = closing.map((f) => dist(second, f.m!));
    // The pose is made from rectangles read at the panel's rest scale and the panel then scales to its exit scale, so the
    // media lands within a few pixels of the thumbnail (the Lightbox panel does not scale: exact there).
    expect(d.every((x, i) => i === 0 || x <= d[i - 1] + 6), `the media turned back while closing: ${d.map((x) => x.toFixed(0))}`).toBe(true);
    expect(dist(second, closing.at(-1)!.m!), "the last closing frame is at the second thumbnail").toBeLessThan(dist(second, rest) * 0.1 + 2);
    expect((await frames(page)).at(-1)!.src?.vis, "the first thumbnail is visible again").toBe(true);
  });
});
