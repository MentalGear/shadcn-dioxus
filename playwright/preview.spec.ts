import { test, expect } from "./fixtures";
import { expectNoAxeViolations, EXCLUDE_VENDORED_CODE_HIGHLIGHT } from "./axe";
import { BASE_URL } from "./base-url";
import { gotoHydrated } from "./hydration";
import { awaitAnimationsSettled } from "./animations";

test.describe("homepage", () => {
  test("should not have any automatically detectable accessibility issues", async ({
    page,
  }) => {
    await gotoHydrated(page, `${BASE_URL}/`, { timeout: 20 * 60 * 1000 }); // Increase timeout to 20 minutes

    // Wait for the page to fully load
    let heroSection = page.locator("#hero");
    await heroSection.waitFor({ state: "visible" });

    // No color-contrast exclusion is needed here: the theme tokens
    // (dev-docs/backlog.md row 39) carry the contrast, and this route has no
    // `.dx-code-block` that would need the narrower exclusion.
    await expectNoAxeViolations(page, "homepage");
  });
});


test.describe("details", () => {
  test("should not have any automatically detectable accessibility issues", async ({
    page,
  }) => {
    await gotoHydrated(page, `${BASE_URL}/component/calendar/`, { timeout: 20 * 60 * 1000 }); // Increase timeout to 20 minutes

    // Wait for the page to fully load
    let componentSection = page.getByRole("heading", { level: 1, name: "calendar" });
    await componentSection.waitFor({ state: "visible" });

    await expectNoAxeViolations(page, "component/calendar", {
      excludeRegions: [EXCLUDE_VENDORED_CODE_HIGHLIGHT],
    });
  });
});

test.describe("style tab", () => {
  test("shows the component's real, current CSS via the debug-build lazy fetch", async ({
    page,
  }) => {
    // Regression guard for the `css_highlight!` construction
    // (preview/src/components/mod.rs, preview/src/main.rs -- dev-docs/
    // dev-loop.md's CSS section, backlog rows 72/76): in debug builds the
    // Style tab does not compile-time-embed `style.css` via
    // `dioxus_code::code!()` (that macro's `include_str!` would force a full
    // rebuild on every edit); it fetches the file's own `asset!()` URL at
    // runtime instead. This asserts that fetch actually lands real CSS
    // text, not a blank/loading/error placeholder.
    await gotoHydrated(page, `${BASE_URL}/component/kbd/`);

    await page.getByRole("heading", { level: 1, name: "kbd" }).waitFor({ state: "visible" });
    // The sections are the library's Accordion/Collapsible: their triggers work once hydrated.
    await page.waitForSelector('html[data-hydrated="true"]', { state: "attached" });
    // Installation and "Manual installation files" are both closed by default (rows 233, 236): the
    // reader opens Installation, then the manual files.
    const manual = page.locator(".dx-component-manual-install");
    await expect(manual).not.toHaveAttribute("data-open");
    await page.locator("h3#installation > button").click();
    await expect(manual).not.toHaveAttribute("data-open");
    // Each click lands inside a panel that has just opened. Its open animation resizes and moves
    // the panel, so a click aimed while it runs can reach the panel's body instead of the control
    // (the collapsible then stays closed): act on the settled panel, never on a moving one.
    const manualTrigger = manual.locator("> .dx-collapsible-trigger");
    await awaitAnimationsSettled(manualTrigger);
    await manualTrigger.click();
    await expect(manual).toHaveAttribute("data-open", "");
    const styleTab = page.getByRole("tab", { name: "style.css" });
    await awaitAnimationsSettled(styleTab);
    await styleTab.click();

    const styleCode = page.locator("pre code", { hasText: ".dx-kbd" });
    await expect(styleCode).toBeVisible({ timeout: 10_000 });
    await expect(styleCode).toContainText(".dx-kbd");
  });
});
