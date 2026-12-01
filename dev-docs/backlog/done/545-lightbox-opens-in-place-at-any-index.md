---
id: 545
title: "Lightbox: an open at any item shows that item in place on its first frame, with its fly-in, never a slide from the first item"
status: "LANDED in the batch of 2026-12-01 BACKLOG, filed 2026-11-30 from the owner's report; reproduced on…"
size: "S to M (inferred): one positioning path…"
area: components
updated: 2026-12-01
---

# Row 545: the Lightbox opens in place at any item

## Item

Owner 2026-11-30: "lightbox, bug: only the 1st item has a fly in effect, others dont. also the slider should not slide
(as it does with non-1st items) but skip the slide animation when an item is activated the first time for the
ligthbox so it is immedialy displayed."

When a lightbox opens at item *k*, the first frame of the dialog shows item *k*. The carousel does not move on the
way in: no slide from the first item, no jump. The fly-in grows item *k* out of its own source, the same as it does for
the first item. Paging after the open (buttons, arrow keys, swipe) slides as it does now. The rule belongs to the
carousel and the Lightbox, not to one demo: it holds for the photo wall, the Lightbox demos and any caller.

## Status / trigger

LANDED in the batch of 2026-12-01 BACKLOG, filed 2026-11-30 from the owner's report; reproduced on the live preview, cause found (Detail). The carousel half landed in the batch of 2026-12-01: `use_carousel_positioned()` is
false until the scroller rests at the selected slide and true after, on both content paths; a windowed carousel starts
its window at the slide asked for, and that slide is the scroller's initial scroll target (`scroll-initial-target`,
Chromium; elsewhere the instant alignment stays one frame later and `use_carousel_positioned` is the hold). The
per-frame spec `playwright/open-in-place-carousel.spec.ts` fails on main `dccc6a68` (photo wall) and passes on the
fix. The Lightbox half (the fly-in measured only once the target is positioned) is row 546. It fixes a defect in row 543's version 1, so it does not wait for the ports. It is the next Lightbox work in the
order, before row 544.

## Size

S to M (inferred): one positioning path of the windowed carousel, possibly the dialog's entering hold, and two specs.

## Detail

### Findings (2026-11-30, live preview at main `dccc6a68`, headless Chromium 1280 x 900)

A probe samples every animation frame from the click: the carousel scroller's `scrollLeft`, the counter, whether the
source is hidden, and whether a `translate`/`scale` transition runs on the dialog media (the flight, as the photo-wall
spec detects it).

- **Photo wall** (`/component/virtual_grid/`, 90,000 photos, the windowed carousel): for a tile other than the first, the
  dialog's first frames show the scroller at `scrollLeft` 0 with the counter already at *k*, and about 40 ms later it
  jumps to slide *k*. Tile 2: 0, then 912; tile 6: 0, then 4,560; tile 4: 0, then 2,736. The flight transition runs
  each time, but toward a slide that is outside the scroller's visible box for those frames. The flight is not seen,
  and what is seen is the wrong photo and then the move. Tile 1 needs no move, so its fly-in is visible: this is the
  owner's "only the 1st item".
- **Lightbox `main` demo** (8 photos, not windowed): every thumbnail (1, 3, 4, 7) opens with the scroller already at its
  slide on the first frame, and the flight runs. This holds at 4x CPU throttling too. The non-windowed path positions
  instantly on mount (`primitives/src/carousel/root.rs`, `instant = first || is_wrap`).

**Cause.** `CarouselVirtualContent` (`primitives/src/carousel/virtual_content.rs`) renders its window around the
selected index, but places the scroller on it in an effect (the align effect, its first active pass, through
`CAROUSEL_SCROLL_TO_JS`) that runs after the dialog has painted. Until then the scroller sits at 0. The dialog's
entering hold (row 535, `DialogEntryState.hold` in `primitives/src/dialog_flight.rs`) waits for the flight's placement,
not for the carousel's first position. This is also the residue that row 543 records ("a Lightbox opened at a
non-zero index shows the first slide for one frame"): on the photo wall it is several frames, not one.

The `main` demo did not reproduce in this headless run. The lane first reproduces on the owner's page in a headed
browser. If the `main` demo slides there, the non-windowed path has a second cause and this row covers it.

### Construction

The flight half of this row (the flight measured before its target is in place) is subsumed by row
[546](../546-fly-in-through-view-transitions.md) (owner 2026-11-30, "record it"): there the open resolves only once the
target reports `ready`, and the old screen stays painted until then. This row keeps the carousel's half, so the open is
right on every path, the plain fade included.


The carousel's first position is part of the open, not an effect after it:

1. The windowed carousel's first active alignment is instant and happens before the content is shown. The
   construction is one of two. Either the scroller's start offset is set in its mount path (the same instant
   `CAROUSEL_SCROLL_TO_JS` call, run from the scroller's `onmounted` before the first reveal), or the carousel exposes
   "positioned" and the Lightbox holds the dialog's entry on it. The lane takes the one that leaves no frame at 0 and
   adds no new handle kind without a grant.
2. The flight measures its target only once the carousel is positioned, so the media it flies to is in the visible box.
3. The non-windowed path keeps its instant mount positioning. A spec pins it (see Proof).

### Proof

- New spec (photo wall, grid and justified layouts): open tile *k* with *k* > 1, sample every frame from the click
  until the entry ends. Every frame in which the dialog is visible has the scroller at slide *k*, and the flight runs
  toward a media whose box lies inside the scroller's visible box.
- The same spec on the Lightbox `main` demo, at thumbnails 1 and 4.
- A negative control: the spec fails on main `dccc6a68`.
- Row 543's residue line about the first slide is removed once this passes.

### Files

`primitives/src/carousel/virtual_content.rs`, possibly `primitives/src/dialog_flight.rs` and
`preview/src/components/lightbox/component.rs`, `playwright/virtual-grid-photo-wall.spec.ts`,
`playwright/lightbox.spec.ts`.
