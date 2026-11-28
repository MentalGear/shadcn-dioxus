import { test, expect } from "./fixtures";
import type { Locator, Page } from "@playwright/test";
import { BASE_URL } from "./base-url";
import { gotoHydrated } from "./hydration";
import { stripAnchorSupportsBlock } from "./no-anchor-engine";
import { fixedViewportBox } from "./viewport-box";
import { measureAtRest } from "./animations";

/**
 * The chart tooltip is the Tooltip's content layer, anchored to one point element (backlog row 517): it escapes the
 * chart box and every clipping or scrolling ancestor, stays with its point when an ancestor scrolls, slides with the
 * anchor (and jumps under `prefers-reduced-motion` and on an engine without CSS anchor positioning), and closes on
 * Escape wherever focus is.
 *
 * The ancestors are made in the page: the demo's chart container is given `overflow: hidden` (with a `transform`,
 * which makes it a containing block for fixed descendants, and `contain: paint`), or its preview frame is made a
 * scroller. A tooltip that is clipped by either would be cut at the ancestor's edge; the cases read where the box
 * is, that it is in the top layer, and what a hit test finds at a point of it that lies outside the ancestor.
 */

const URL = `${BASE_URL}/component/area_chart/`;
const FRAME = "#component-preview-frame";
const OFFSET = 10;
const TOLERANCE = 1.5;

type Box = { x: number; y: number; width: number; height: number };

const chartOf = (page: Page): Locator => page.locator(`${FRAME} .dx-chart [data-slot="chart"]`).first();
const tooltipOf = (page: Page): Locator => page.locator(`${FRAME} [data-slot="chart-tooltip"]`).first();
const anchorOf = (page: Page): Locator => page.locator(`${FRAME} [data-slot="chart-tooltip-anchor"]`).first();

async function box(l: Locator): Promise<Box> {
  return measureAtRest(l);
}

/** The chart box, each category's point x and the plot's vertical extent, with the chart scrolled into view. */
async function measure(page: Page) {
  const chart = chartOf(page);
  await chart.scrollIntoViewIfNeeded();
  const c = await box(chart);
  const bands = page.locator(`${FRAME} [data-slot="chart-hit-band"]`);
  const n = await bands.count();
  const xs: number[] = [];
  for (let i = 0; i < n; i++) xs.push(Number(await bands.nth(i).getAttribute("data-x")));
  const first = await box(bands.first());
  return { chart: c, n, pointX: (i: number) => xs[i], plotTop: first.y - c.y, plotBottom: first.y + first.height - c.y };
}

/** Every pixel row of the tooltip is inside the viewport. */
async function expectInViewport(tooltip: Locator) {
  await expect
    .poll(async () => {
      const t = await box(tooltip);
      const v = await fixedViewportBox(tooltip.page());
      return t.x >= -0.75 && t.y >= -0.75 && t.x + t.width <= v.width + 0.75 && t.y + t.height <= v.height + 0.75;
    })
    .toBe(true);
}

/**
 * What a hit test finds at the tooltip's point `(x, y)`: the tooltip (or a child of it) when nothing clips it there. The
 * tooltip takes no pointer events, so the probe lifts that for the read.
 */
async function hitTestFindsTooltip(tooltip: Locator, x: number, y: number): Promise<boolean> {
  return tooltip.evaluate(
    (el, p) => {
      const saved = (el as HTMLElement).style.pointerEvents;
      (el as HTMLElement).style.pointerEvents = "auto";
      const hit = document.elementFromPoint(p.x, p.y);
      (el as HTMLElement).style.pointerEvents = saved;
      return !!hit && el.contains(hit);
    },
    { x, y },
  );
}

test.describe("the chart tooltip escapes its container", () => {
  test.beforeEach(async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await gotoHydrated(page, URL, { timeout: 20 * 60 * 1000 });
  });

  test("it is on the top layer, outside the chart's own box", async ({ page }) => {
    const m = await measure(page);
    const tooltip = tooltipOf(page);
    await page.mouse.move(m.chart.x + m.pointX(m.n - 1), m.chart.y + m.plotTop + 30);
    await expect(tooltip).toHaveAttribute("data-state", "open");
    await expect(tooltip).toHaveAttribute("popover", "manual");
    expect(await tooltip.evaluate((el) => el.matches(":popover-open")), "the box is in the top layer").toBe(true);
    const t = await box(tooltip);
    expect(t.x + t.width, "it reaches past the chart box's right edge").toBeGreaterThan(m.chart.x + m.chart.width);
    await expectInViewport(tooltip);
  });

  test("inside a clipping, transformed ancestor it is fully visible and stays with its point", async ({ page }) => {
    const m = await measure(page);
    // The chart container clips its descendants and is a containing block for fixed ones.
    await page.evaluate((sel) => {
      const el = document.querySelector(sel) as HTMLElement;
      el.style.overflow = "hidden";
      el.style.transform = "translate(0, 0)";
      el.style.contain = "paint";
    }, `${FRAME} .dx-chart`);
    const clip = await box(page.locator(`${FRAME} .dx-chart`).first());
    const tooltip = tooltipOf(page);
    const px = m.pointX(m.n - 1);
    const y = m.plotTop + 30;
    await page.mouse.move(m.chart.x + px, m.chart.y + y);
    await expect(tooltip).toHaveAttribute("data-state", "open");
    await expect
      .poll(async () => {
        const t = await box(tooltip);
        return Math.abs(t.x - (m.chart.x + px + OFFSET)) <= TOLERANCE && Math.abs(t.y - (m.chart.y + y)) <= TOLERANCE;
      }, { message: "it sits 10px right of its point, its top edge on the point's y" })
      .toBe(true);
    const t = await box(tooltip);
    expect(t.x + t.width, "its box lies partly outside the clipping ancestor").toBeGreaterThan(clip.x + clip.width + 20);
    // A point of the box outside the ancestor still hits the tooltip: nothing clips it.
    const outsideX = Math.min(clip.x + clip.width + 15, t.x + t.width - 2);
    expect(await hitTestFindsTooltip(tooltip, outsideX, t.y + t.height / 2), "hit test outside the clip").toBe(true);
    await expectInViewport(tooltip);
  });

  test("inside a scrolling ancestor it is fully visible and follows its point when the ancestor scrolls", async ({ page }) => {
    const m = await measure(page);
    // The preview frame becomes a scroller one chart tall, with room below the chart to scroll through.
    await page.evaluate((sel) => {
      const frame = document.querySelector(sel) as HTMLElement;
      const chart = frame.querySelector(".dx-chart") as HTMLElement;
      const spacer = document.createElement("div");
      spacer.style.height = "400px";
      frame.appendChild(spacer);
      frame.style.overflow = "auto";
      frame.style.height = `${chart.getBoundingClientRect().height + 40}px`; // rest-ok: the chart is static; its only animation is the tooltip fade, which moves opacity only
      frame.style.maxHeight = frame.style.height;
    }, FRAME);
    const m2 = await measure(page);
    const frameBox = await box(page.locator(FRAME).first());
    const tooltip = tooltipOf(page);
    const px = m2.pointX(m.n - 1);
    const y = m2.plotTop + 30;
    await page.mouse.move(m2.chart.x + px, m2.chart.y + y);
    await expect(tooltip).toHaveAttribute("data-state", "open");
    const before = await box(tooltip);
    expect(before.x + before.width, "it reaches past the scroller's right edge").toBeGreaterThan(frameBox.x + frameBox.width);
    expect(await hitTestFindsTooltip(tooltip, before.x + before.width - 2, before.y + 4), "hit test outside the scroller").toBe(true);
    await expectInViewport(tooltip);

    // The ancestor scrolls 30px: the point moves up with its content, and the tooltip with it.
    await page.locator(FRAME).first().evaluate((el) => (el.scrollTop += 30));
    await expect
      .poll(async () => {
        const t = await box(tooltip);
        return Math.abs(t.y - (before.y - 30)) <= TOLERANCE && Math.abs(t.x - before.x) <= TOLERANCE;
      }, { message: "the tooltip scrolled with its point" })
      .toBe(true);
  });

  test("Escape closes it wherever focus is", async ({ page }) => {
    const m = await measure(page);
    const tooltip = tooltipOf(page);
    await page.mouse.move(m.chart.x + m.pointX(1), m.chart.y + m.plotTop + 30);
    await expect(tooltip).toHaveAttribute("data-state", "open");
    await page.keyboard.press("Escape");
    await expect(tooltip).toHaveCount(0);
  });
});

test.describe("motion", () => {
  /** Records the open tooltip's left every animation frame from now until `frames` have passed. */
  async function sampleLeft(page: Page, frames: number): Promise<number[]> {
    return page.evaluate(
      (n) =>
        new Promise<number[]>((resolve) => {
          const out: number[] = [];
          let k = 0;
          const tick = () => {
            const tip = document.querySelector('#component-preview-frame [data-slot="chart-tooltip"]');
            if (tip && tip.getAttribute("data-state") === "open") out.push(tip.getBoundingClientRect().x); // rest-ok: a sampler: it measures the tooltip while it moves, frame by frame
            if (++k < n) requestAnimationFrame(tick);
            else resolve(out);
          };
          requestAnimationFrame(tick);
        }),
      frames,
    );
  }

  /** Opens the tooltip at the first point, then moves to the third and returns the lefts sampled on the way. */
  async function moveBetweenPoints(page: Page): Promise<{ from: number; to: number; samples: number[] }> {
    await gotoHydrated(page, URL, { timeout: 20 * 60 * 1000 });
    const m = await measure(page);
    const tooltip = tooltipOf(page);
    const y = m.chart.y + m.plotTop + 60;
    await page.mouse.move(m.chart.x + m.pointX(0), y);
    await expect(tooltip).toHaveAttribute("data-state", "open");
    // Two renders open: the anchor may slide from here on (`data-motion`).
    await page.mouse.move(m.chart.x + m.pointX(0) + 2, y);
    await expect(anchorOf(page)).toHaveAttribute("data-motion", "true");
    await page.waitForTimeout(500);
    const from = (await box(tooltip)).x;
    const sampled = sampleLeft(page, 60);
    await page.mouse.move(m.chart.x + m.pointX(2), y);
    const samples = await sampled;
    return { from, to: m.chart.x + m.pointX(2) + OFFSET, samples };
  }

  test("moving between points slides the tooltip with its anchor", async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "no-preference" });
    const { from, to, samples } = await moveBetweenPoints(page);
    const between = samples.filter((x) => x > from + 2 && x < to - 2);
    expect(to - from, "it moved").toBeGreaterThan(20);
    expect(between.length, "frames between the two positions").toBeGreaterThan(1);
    await expect.poll(async () => Math.abs((await box(tooltipOf(page))).x - to), { message: "it arrives at the new point" }).toBeLessThanOrEqual(TOLERANCE);
  });

  test("under reduced motion it jumps from point to point", async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    const { from, to, samples } = await moveBetweenPoints(page);
    const between = samples.filter((x) => x > from + 2 && x < to - 2);
    expect(to - from, "it moved").toBeGreaterThan(20);
    expect(between, "no frame between the two positions").toHaveLength(0);
    expect(Math.abs(samples[samples.length - 1] - to)).toBeLessThanOrEqual(TOLERANCE);
  });
});

test.describe("an engine without CSS anchor positioning", () => {
  test("it still escapes the chart box, beside its point, and jumps between points", async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "no-preference" });
    await gotoHydrated(page, URL, { timeout: 20 * 60 * 1000 });
    await stripAnchorSupportsBlock(page);
    // The chart's own sheet turns the slide off where `anchor-name` is unsupported; this engine supports it, so the
    // same rule is applied by hand.
    await page.addStyleTag({ content: '[data-slot="chart-tooltip-anchor"] { transition: none !important; }' });
    const m = await measure(page);
    const tooltip = tooltipOf(page);
    const y = m.chart.y + m.plotTop + 30;
    const last = m.n - 1;
    for (const i of [1, last]) {
      await page.mouse.move(m.chart.x + m.pointX(i), y);
      await expect(tooltip).toHaveAttribute("data-state", "open");
      await expect
        .poll(
          async () => {
            const t = await box(tooltip);
            return Math.abs(t.x - (m.chart.x + m.pointX(i) + OFFSET)) <= 2 && Math.abs(t.y - y) <= 2;
          },
          { message: `beside point ${i}` },
        )
        .toBe(true);
    }
    const t = await box(tooltip);
    expect(t.x + t.width, "past the chart box's right edge").toBeGreaterThan(m.chart.x + m.chart.width);
    await expectInViewport(tooltip);
  });
});
