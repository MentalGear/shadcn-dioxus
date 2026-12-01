---
id: 546
title: "The fly-in runs on the platform's View Transitions: the source and the target share a name, the browser flies and cross-fades them"
status: "LANDED in the batch of 2026-12-01, built on lane flight-view-transitions; the construction approved…"
size: "M (inferred): the flight hook and its…"
area: primitives
updated: 2026-12-01
js-grant: js_file_bytes=1664, bytes=3775 (the main loop's grant, owner 2026-12-01; measured on the lane's merged tree: the flight command adds bridge.js 33475->35139, ts/bridge.ts 61792->65271 and types/bridge.d.ts 8327->8623, while dialog_flight.rs, its FLIP CSS and its two onmounted handles go)
---

# Row 546: the fly-in through View Transitions

## Item

The fly-in of [row 535](./535-lightbox-fly-in-from-the-clicked-item.md) (the clicked item grows into the dialog and
shrinks back) runs on same-document View Transitions instead of a FLIP of the real media. The clicked element and the
dialog's target carry the same `view-transition-name` for the flight. The browser captures the source, flies a ghost above
everything (the modal `<dialog>` included), morphs its box and cross-fades it into the live target, then removes it. The
ghost is the source's and the target's own pixels, so it matches both ends by construction: no caller defines a ghost.

Owner 2026-11-30, asking how the fly-in should be constructed: "it would be best to have in the API a defined component
that is being cloned for the fly-in animation, and a starting state of it and the end state of it [...] the ghost object,
can simply be faded out once it has reached the end state". View Transitions are that ghost, built by the platform. Asked
"Is this truly the best construction? And could we possibly use CSS view transitions or so?", then, on the pointer being
captured during a flight: "the pointer being briefly unavailable after a user-interaction and during a transition is
really not a UX issue", and "record it".

## Status / trigger

LANDED in the batch of 2026-12-01, built on lane `flight-view-transitions`; the construction approved by the owner 2026-11-30.

**Built.** `primitives/src/flight.rs` (`dioxus_primitives::flight`, re-exported from `dialog`): `use_flight()`,
`Flight::source(item)` (a `data-dx-flight-source` attribute), `Flight::at(item)` for the new `DialogRootProps::flight`
(also on the themed `Dialog`), and `FlightTarget { flight, item, ready }`. The dialog's open state passes a pure state
machine (`Gate`, unit-tested) in `DialogRoot`, before the root and the driver, so the content stays mounted while a flight
plays back. The page side is one session command of the bridge, `FlightStep` (`start`, `land`, `reverse`) with
`FlightReport` (`plain`, `captured`, `finished`): the page names elements inline (`view-transition-name` and
`view-transition-class: dx-flight`), holds the update callback until `land` (which also waits for the target's images to
decode) or the 300 ms bound, and reverses the pseudo-elements' animations. `data-dx-flight` on the `<dialog>` turns off
the panel's own transition during a flight, and `"reverse"` hides it with `:root:not(:active-view-transition)` in the
frame the transition ends. The look is `::view-transition-*(*.dx-flight)` in `dialog/style.css`. The Lightbox takes
`flight: Option<Flight>` (its slides are `FlightTarget`s whose `ready` is row 545's `use_carousel_positioned()`), and the
Lightbox demo, the photo wall and the dialog's `lightbox` demo use it. Row 535's FLIP (`dialog_flight.rs`, `DialogMedia`,
`use_lightbox_source`, `LightboxSource`, the `data-dx-lightbox-*` CSS) is deleted, and its two `onmounted` handles with it.

**Proven** (debug SSG, Chromium 157, `playwright/flight.spec.ts`, 12 cases, 3 of 3 runs green with `lightbox.spec.ts` and
`virtual-grid-photo-wall.spec.ts`, 36 tests a run): the open at item 4 of the Lightbox demo and of the photo wall's grid
and justified layouts flies `::view-transition-group(dx-flight)` from the source's box to the target's, never paints
another slide, and names exactly one element while it flies and none outside; a close mid-entry plays back to the
thumbnail with no painted frame of the dialog after it; a close after paging flies to the item shown (Lightbox demo, grid);
a tile scrolled out of the window, a removed thumbnail, reduced motion and a deleted `startViewTransition` give no flight.

**Open elsewhere.** The justified layout's close starts its flight from the slide, but the justified wall replaces the
tile's photo with its placeholder image once the dialog closes, also on the plain close, so the flight's live end element
leaves mid-flight; the spec asserts the start only, and row [547](./547-justified-wall-swaps-the-closed-tile-for-its-placeholder.md)
holds the defect. Firefox 144+ and Safari 18+ are not run (only Chromium is installed in the containers): it is one of the
owner's browser checks in `STATUS.md`. The rest of the dialog family is row 535's, after the ports.

It follows row
[545](./done/545-lightbox-opens-in-place-at-any-index.md) (the carousel's first position) and replaces row 535's FLIP for the
Lightbox and the photo wall. Row 535's fly-in for the rest of the dialog family stays after the ports (owner 2026-11-29:
"Keep both after the ports"), and it is built on this construction when it comes.

The JavaScript raise of the flight command is the main loop's grant in the front matter, measured on the lane's merged tree. Owner 2026-12-01: "you can approve JS raises yourself when they make sense, we only need to mechanism so you know that it is not expanding unnecessary".

## Size

M (inferred): the flight hook and its bridge verb (start, resolve, reverse), the Lightbox's and the photo wall's move
onto it, the deletion of `dialog_flight.rs`'s pose and its CSS, and the specs.

## Detail

### Why not the FLIP of the real media (measured 2026-11-30, live preview at main `dccc6a68`)

The current FLIP poses the dialog's real media inside the panel and its carousel:

- It is clipped. At the pose, 2 % of the media's area lies inside its clipping ancestors (the carousel content, the
  carousel viewport's `overflow: clip`, the `<dialog>`). Lightbox demo, thumbnail 8.
- It starts invisible. The flight starts while the dialog's opacity is 0. The source hides at 135 ms, and the media is at
  opacity 0.41 at 214 ms, so the motion out of the thumbnail is not seen.
- It flies to a target measured before it is in place: row 545's photo-wall case.
- It expresses only a translate and one uniform scale: no aspect change (a cover-cropped square tile into a contained 4:3
  photo), no corner radius change, no change of content (a blog card into an article header).

A caller-defined ghost in the top layer, a `popover="manual"` element inside the dialog with one look function per
fly-in, fixes the first three. It adds a second rendering of each item, which can drift from the real ones. View
Transitions fix all four with no second rendering.

### What was verified (Chromium 157, a throwaway page, 2026-11-30)

The test page and script are in the session scratchpad (`vt/page.html`, `vt/run.js`, `vt/run2.js`). They show a grid of
square cover-cropped thumbnails, a modal `<dialog>` with a 4:3 contained photo inside an `overflow: clip` box, and a
DOM update that lands 40 ms late, the way a Dioxus render does.

- The old screen stays painted while the update callback's promise is pending. The flight starts when it resolves.
- The ghost paints above the modal dialog's top layer, unclipped. Its box morphs square to 4:3 with
  `::view-transition-image-pair(hero) { overflow: clip; border-radius }` and `object-fit: cover` on the old and new
  images, and it cross-fades into the live target.
- A close during the entry reverses. The pseudo-elements' own animations (`document.getAnimations()`, ten of them) take
  `reverse()`, and the flight plays back to the source. The dialog closes when the transition's `finished` resolves, and
  no sampled frame shows the open dialog after the flight ended. Starting a second transition instead skips the first and
  jumps, so the reverse is the construction.
- Keyboard input reaches the dialog during a flight: Escape fired `cancel`.
- The pointer is captured during a flight: a click on a thumbnail 120 ms into the close flight is lost, and
  `::view-transition { pointer-events: none }` does not pass it through. The owner ruled this out as a UX issue
  (2026-11-30).

### Construction

```rust
let flight = use_flight();                         // one per collection, keyed (an index, an id)
img { ..flight.source(i), src: thumb }             // where key i flies from and back to
Lightbox { flight, .. }                            // the slide shown is the target once it is ready
Dialog { flight: (flight, key), .. FlightTarget { ready, .. } }   // any dialog, one target
```

1. **Open.**
   1. The source of the opened key gets the name.
   2. `startViewTransition` runs, and its callback sets the dialog open.
   3. The callback's promise resolves when the target reports `ready` (for the Lightbox: the carousel is positioned at
      the slide, row 545), or at a bound. While it waits, the old screen stays up, so a wrong first frame is never
      painted.
   4. The name moves from the source to the target before the resolve.
2. **Close.** During a running entry, the flight's animations reverse and the dialog closes on `finished`. Otherwise a
   new transition runs from the target to the source of the key shown. The Lightbox reads it by the current index, and
   the photo wall scrolls that tile into view first, as it does now. With no source on screen, the plain exit runs.
3. **Without View Transitions** (an unsupported engine, the desktop webview until proven, `prefers-reduced-motion`):
   no name is set, and the plain fade runs.
4. **Names.** Only the one source of the flight and the one target carry the name, for the flight's duration, so the
   uniqueness the platform demands holds by construction.
5. **Look.** CSS per name: the default morph with a clipped, rounded image pair, and a caller's own
   `::view-transition-old/new(<name>)` rules for anything else (a blog card into an article header). No look function,
   no second rendering.
6. **Bridge.** One verb for start, resolve and reverse (or `web-sys`, if the bridge rules allow it). The size raise is
   the main loop's call (owner 2026-11-14: "you can handle js raises from now on yourself").

### Proof

- A per-frame spec on the Lightbox demo and the photo wall (grid and justified). For an open at item *k* > 1: no frame
  shows another slide, a `::view-transition-group` animates from the source's box to the target's, and the source and
  target never paint together outside the flight.
- A close mid-entry reverses to the source, with no frame of the open dialog after it.
- A close after a page of the carousel flies to the tile of the photo shown. A tile scrolled out of the window exits
  plainly.
- Reduced motion and a missing `startViewTransition` give the plain fade (a spec that deletes the method).
- Firefox 144+ and Safari 18+ run the specs before the FLIP code is deleted. The desktop webview is checked when a
  desktop build exists (row 23).
- A negative control: the per-frame spec fails on main `dccc6a68`.

### Residue

- **One transition per document.** A second one (a theme switch) skips a running flight. The flight ends at its end
  state, which is correct but not animated.
- **The pointer is captured for the flight's duration**, about 300 ms. A click in that window is lost. The owner ruled
  it out as a UX issue on 2026-11-30.
- **The screen is frozen while the open waits for `ready`.** The bound limits it.
- **The source is a snapshot at its own size.** A small thumbnail is soft in the first frames, until the cross-fade
  reaches the live target.
- **The platform owns the timing.** The construction adds browser-only JavaScript while the port plan removes page
  scripts.
