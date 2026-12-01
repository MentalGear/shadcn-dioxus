---
id: 552
title: "Components copy no platform-owned state; accessibility semantics are declared data checked against the browser; rules as types; the colour contract"
status: "APPROVED 2026-12-01, before the ports. This applies the owner's rule of 2026-11-07, recorded in…"
size: "M-L (inferred)."
area: primitives
updated: 2026-12-01
---

# Row 552: Components copy no platform-owned state; declared semantics; rule types; the colour contract

## Item

The part of the drafting design that changes the components themselves, so it comes before the ports. The prelude
built on top of it is row [554](./554-the-prelude-one-model-changed-only-by-update-and-its-message-log.md). The
whole design, its map and its sources:
[`drafting-ui-one-owner-per-fact-2026-12-01.md`](../research/drafting-ui-one-owner-per-fact-2026-12-01.md).
It applies the principle recorded in [`decisions.md`](../decisions.md): **every fact has exactly one owner, the party
that cannot be wrong about it.**

1. **State the platform owns is never copied.** The browser computes focus (`document.activeElement`), hover,
   scroll position, text selection, input composition and animation timelines. Components react to the platform's
   events when they must decide something, which is row [509](./509-rust-decision-contract.md)'s decision contract,
   and hold no copy.
   - **The audit, first:** list every component that copies browser-owned state into Rust today. Row
     [542](./542-one-generated-item-table-read-by-the-gates.md)'s item table finds the candidates.
   - Each copy becomes one of: a fix in this row; a note to the port row that owns the file, saying "delete, do not
     port"; or a recorded exception with its reason.
   - The ports that move focus code (rows [447](./447-phase-0-7-the-order-runtime.md),
     [456](./456-port-3-ov-overlay-core-escape-dismiss-open-focus.md) and
     [462](./462-port-roving-focus-78-set-focus-sites.md)) read the audit before they start.
2. **Accessibility semantics are declared data.**
   - A component's role, name (`Label`) and states are typed data in Rust. That data is the single source.
   - It is rendered into ARIA in the DOM for the web, into AccessKit nodes for the native target, and into the
     identities that tests and agents query, headless (row 554's test harness).
   - The browser's computed name equals the declared one by the specification, not by a second implementation. The
     accessible-name algorithm gives `aria-labelledby` and `aria-label` precedence over everything else, and
     components emit their declared name that way. A visible label is a text node rendered from the same `Label`,
     pointed at by `aria-labelledby`, so the name the user sees is the accessible name.
   - **The browser is the oracle, in CI.** A Playwright gate compares the browser's computed accessibility tree
     (Playwright's ARIA snapshots) with the declared tree for every compiled variant.
   - Plain elements (`p`, headings, lists) take their role from the tag through the published HTML accessibility
     mapping. Our table of that mapping is checked by the same gate.
   - **Not computed by us:** Blitz builds an AccessKit tree in Rust, but `blitz-dom` 0.2.4's is 78 lines that map tags
     to roles, with no ARIA and no names (read 2026-12-01). It cannot be the source, and the declared data does not
     need it.
3. **Rules are types.**
   - `Label`: a non-empty accessible label, wherever a component requires one. Row
     [548](./548-public-gesture-primitive-an-axis-with-snap-points.md)'s action snaps are the first users.
   - `Href`: a link target that refuses `javascript:` and other script-bearing schemes when it is constructed, used by
     every prop that takes a URL.
   - Renames ship as `#[deprecated(note = "renamed to …")]` aliases. `rustc` warns, and `rustfix` migrates code and
     stored drafts alike. Each change goes through `check-public-api` and the changelog.
4. **The colour contract.** Contrast is the stylesheet's responsibility (owner 2026-12-01).
   - Colours are theme tokens in pairs, each background token with its foreground token, as `--card` and
     `--card-foreground` already are. The tokens are registered with `@property` (`syntax: '<color>'`), so CSS itself
     rejects a value that is not a colour.
   - A custom background derives its foreground: `contrast-color()` where the engine has it, and otherwise relative
     colour syntax (`oklch(from var(--bg) …)`) choosing a light or dark ink by the background's lightness.
   - Text over an image takes a scrim token, because CSS cannot read the image's pixels.
   - Each engine's support for `contrast-color()`, relative colour syntax and `@property` is confirmed with a source
     and a date before it is relied on.

The owner's words (2026-12-01), in order:

- "Transient UI state … stays inside the components, by design. Is this truly the optimal design?"
- "Let's map all features up to their boundaries where we are not in control anymore, and ensure we solve all at the
  most common root we can access."
- "very well, make sure all is documented properly."
- On the order: "should our new design be placed before the ports? Is the backlog/roadmap order correct overall?",
  then "approved".

## Status / trigger

APPROVED 2026-12-01, **before the ports**. This applies the owner's rule of 2026-11-07, recorded in `STATUS.md`: "every
row that would be needed whether or not the port happens comes first". The audit decides which copies the ports
delete instead of porting them. The declared semantics and the rule types change the ARIA output and the props of
the components the ports own, so the ports build on the final API. Row 553 does not depend on this row. Row 554 follows it and runs alongside the ports. When
the row opens, repeat the Dioxus check of row 551 against the then-current Dioxus first.

## Size

M-L (inferred).

## Detail

- **Dioxus in development, checked 2026-12-01** (the full findings are in row 551's Detail and row
  [525](./525-dioxus-0-8-readiness-ledger.md)).
  - **Accessibility.** Dioxus has no accessibility data model, and Blitz states AccessKit as a goal at 0.3.0-beta.
    The declared semantics are ours to own, and the AccessKit rendering is built against the Blitz of its day.
  - **Elements.** `rsx!` expands to a const builder with trait-based elements and `define_elements!` (0.8.0-alpha.2).
    Whether the declared semantics render through typed elements is evaluated when the row opens.
- **How this construction was reached** (2026-12-01).
  - **Keeping transient UI state in components** was wrong: the platform owns it, and a copy is a second source.
  - **Driving tests through a computed accessibility tree** would reimplement the browser's accessible-name algorithm.
    Browsers give page scripts no cross-browser way to read the computed tree; test drivers read it through the
    DevTools protocol or WebDriver BiDi. Declared semantics, emitted through the highest-precedence ARIA, make the
    browser's result equal by the specification.
- **Proof.**
  - **The audit:** its list, with each item fixed, handed to its port row, or recorded as an exception.
  - **Semantics:** the ARIA-snapshot gate is green for every variant, with a negative control: a component whose
    declared name differs from its rendered one makes the gate red.
  - **Rule types:**
    - `Label`: a component that requires a label cannot be called without one (a compile-fail test);
    - `Href`: constructing one from `javascript:alert(1)` is refused, and a unit test lists the refused schemes.
  - **Colour:**
    - a spec reads the computed foreground over a custom light background and a custom dark one, and each meets
      WCAG AA contrast;
    - a non-colour token value is rejected.
- **Residue** (only at boundaries we do not control).
  - Engine support for `contrast-color()`.
  - Text over an image relies on the scrim token.
  - The accessible-name specification and assistive technology decide the rest of accessibility.
  - Each rule type is an API change for existing callers, made through deprecation.
