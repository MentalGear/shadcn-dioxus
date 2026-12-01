---
id: 544
title: "Evaluate the scroll-driven sheet (React Aria, \"Scrolling is All You Need\") for the Drawer and the other swipe and drag components"
status: "BACKLOG, not started. Starts only with the owner's approval (owner 2026-11-28: \"require my approval…"
size: "S-M (estimate): reading the article and…"
area: overlays
updated: 2026-12-01
---

# Row 544: Evaluate the scroll-driven sheet for the Drawer and other components

## Item

Evaluate whether the method of React Aria's article "Scrolling is All You Need: Building a Swipeable Sheet"
(https://react-aria.adobe.com/blog/sheet) should replace the Drawer's swipe handling, and for which other components it
could be useful. The method builds a swipeable sheet with no JavaScript touch handling: the overlay is a scroll container
twice the viewport's height with the sheet in its lower half; scroll snapping gives the open and closed rest positions
(and partial snap points through 1 px markers with `scroll-margin-top: 100dvh`); `scroll-behavior: smooth` animates the
open; a CSS scroll-driven animation (`view-timeline`, `view-timeline-inset: 0 100dvh`) drives the swipe's keyframes; an
`IntersectionObserver` unmounts the sheet once it is scrolled out; `overscroll-behavior` chains scrolling between the sheet
and its content. The article builds it on React Aria's existing Modal and names no other component it applies to.

The owner's words (2026-11-28): "dont run this now, but backlog at the relevant place (probably before the rust port?):
evaluate whether we should integrate this method for the drawer and/or for what other components it could be useful".

## Status / trigger

BACKLOG, not started. **Starts only with the owner's approval** (owner 2026-11-28: "require my approval before
starting the 'native-scroll hack' evaluation, as it is rather expensive"): no lane takes it, and no session schedules it,
until the owner says go. Placed before the ports (step 8 of "Next" in `dev-docs/STATUS.md`), after the Lightbox's version 1
(rows 535 and 543), because two ports rewrite exactly the code the method could remove: row
[455](./455-port-3-gs-gestures-slider-resizable-drawer-toast-pan.md) (3.GS: the gestures of the slider, Resizable,
Drawer, Toast and pan) and row [464](./464-port-3-ca-carousel-rust-arms-next-to-the-frozen-legacy.md) (3.CA: the
Carousel). Code the method makes unnecessary is deleted, not ported. The verdict is due before row 455 starts.

## Size

S-M (estimate): reading the article and the specifications it relies on (S), a spike of the Drawer on the method
measured against the current Drawer on the existing drawer specs (S-M), and a verdict per candidate component (S).

## Detail

- **Candidates to judge, each with a verdict (adopt / adopt in part / not):**
  - The Drawer (`primitives/src/drawer.rs`, its drag-to-dismiss and snap points; `drawer.spec.ts`, `drawer-snap.spec.ts`,
    `drawer-non-modal.spec.ts`).
  - The Sheet (the edge panel on `DialogContent`, `preview/src/components/sheet/`), which today has no swipe.
  - Toast's swipe-to-dismiss (row 455's scope).
  - The Carousel's drag (`primitives/src/carousel/drag.rs`, row 464's scope): native scroll snapping for slides is a
    neighbour of this method; say whether it fits the Carousel's measured group (rows 463-467: the owner measures each
    port on real devices).
  - The Lightbox's swipe-to-dismiss, a non-goal of its version 1 (row 543) that comes after the ports: say whether this
    method would make it cheap.
  - Any other component the evaluation finds (search for pointer and touch drag handlers in `primitives/src/`).
- **Questions the evaluation answers with evidence:** browser support of each CSS feature the method needs (scroll-driven
  animations and `view-timeline`, `timeline-scope`, `animation-composition`, `scroll-margin` snapping, `dvh`) in Chromium,
  WebKit and Firefox with sources and dates, and what the Drawer does where one is missing; the desktop webview (row [23](./023-preview-s-desktop-feature-lacks-dioxus.md))
  and the Blitz `native` arm; the dialog family's focus, `aria-modal`, Escape and scroll-lock behaviour (row 459) on a
  scroll-container overlay; the entry and exit motions of rows 516 and 523 and a close in the middle of the entry;
  `prefers-reduced-motion`; the on-screen keyboard (`keyboard_inset.rs`); what of the Drawer's Rust and JavaScript it
  deletes (lines, bridge bytes, `check-js-volume`), and what the method itself costs.
- **The repository's rules that bear on it:** Rust first and browser APIs through the bridge (`dev-docs/js-interop.md`);
  a method that removes JavaScript is in the direction of row 434's plan; a public API change of the Drawer is the
  owner's decision.
- **Proof of the spike:** the existing drawer specs pass on the method, or each failing one is named with the behaviour
  that differs; a swipe and a snap on a touch-emulated release build; the bytes removed.
- **Output:** a research note under `dev-docs/research/` with the verdict per component, and a row for each adoption it
  recommends, placed before the port row that would otherwise port that component's drag code.
- **Its verdict picks an engine, not an API:** row [548](./548-public-gesture-primitive-an-axis-with-snap-points.md) (the public gesture primitive, approved 2026-12-01) models every swipe as an axis with snap points under one API, with a kernel engine and a scroll engine; this row says which engine each use takes.
- **The hypothesis to test (2026-12-01, inferred, not measured):** native scroll snapping carries the drag on touch, its
  momentum and rubber band, the snap choice, the detents and pages, and a scroll-driven backdrop fade, with no per-frame
  JavaScript. Code is still needed for three things: reporting the committed snap to Rust (one listener when the scroll
  ends), returning a classification card to rest (one scroll call), and a mouse drag on desktop (a scroll container
  does not drag with a mouse). It does not fit the Slider or Resizable, which map a position to a value, nor a tuned
  resistance curve. Expected verdict: the scroll engine for the sheet family and the Carousel, the kernel engine for
  classification. Measure each claim; the support of each feature per engine needs a source and a date.
