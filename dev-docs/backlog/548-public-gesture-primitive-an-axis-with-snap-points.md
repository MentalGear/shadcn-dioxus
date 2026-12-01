---
id: 548
title: "Public gesture primitive: an axis with snap points (swipe to classify, swipe to dismiss, detents, pages)"
status: "APPROVED 2026-12-01. Built after the ports, together with row 455 (3.GS, which builds the…"
size: "L (inferred): the snap model, the…"
area: primitives
updated: 2026-12-01
---

# Row 548: Public gesture primitive, an axis with snap points

## Item

One public primitive for every drag that settles somewhere: `use_gesture`. Its model is **an axis with snap points**.
Swipe to classify, swipe to dismiss, a drawer's detents and a carousel's pages are the same thing in that model and
differ only in data:

- **Classify** (a card in a list or carousel): snaps Up ("Keep"), rest, Down ("Discard"); a commit acts, the card
  returns to rest.
- **Dismiss** (Lightbox, Toast): snaps rest and Down ("Close"); a commit leaves.
- **Detents** (Drawer): closed, half, open.
- **Pages** (Carousel): one snap per slide on the horizontal axis.

Release has one rule for all of them: project the release position by its velocity (position + velocity x decay) and
settle on the nearest allowed snap. A flick and a long drag are the same decision; there is no separate flick threshold.

The owner's words (2026-12-01), on whether the Slider and Carousel can be customised with a per-item swipe up or down
for classification, a drag restricted to one direction, and swiping in the Lightbox: "I concur that the planned general
gesture component is the right spot", "it should be a public primary gesture component", and on this construction:
"Very well, I concur."

## Status / trigger

APPROVED 2026-12-01. Built after the ports, together with row
[455](./455-port-3-gs-gestures-slider-resizable-drawer-toast-pan.md) (3.GS, which builds the recogniser: pointer
capture, the gesture epoch, click suppression). Row [464](./464-port-3-ca-carousel-rust-arms-next-to-the-frozen-legacy.md)
(3.CA) moves the Carousel onto it. Only the engine choice depends on row
[544](./544-evaluate-scroll-driven-sheet-for-drawer-and-swipe-components.md) (the scroll-driven sheet evaluation, not
approved): without row 544's verdict every use runs on the kernel engine.

## Size

L (inferred): the snap model, the kernel function and its test vectors, the public handle, the page adapter's custom
properties, the moves of Toast, Drawer and the Lightbox, the specs.

## Detail

- **API, in the shape of row [546](./done/546-fly-in-through-view-transitions.md)'s `use_flight`.** One handle per
  collection, keyed per item, spread onto any element; there is no wrapper element, so it works on a `CarouselItem`, a
  list row or a slide. A thin `Gesture { .. }` component wraps the handle for the one-element case.

  ```rust
  let swipe = use_gesture(Gesture {
      axis: Axis::Y,
      snaps: vec![Snap::action(-1.0, "Keep"), Snap::REST, Snap::action(1.0, "Discard")],
      settle: Settle::Return, // Settle::Leave for a dismiss
  });
  CarouselItem { ..swipe.attrs(i), .. }
  use_effect(move || if let Some((i, act)) = swipe.committed() { classify(i, act) });
  ```

  Snap positions are fractions of the element's size, or pixels.
- **The physics is Rust, in the decision kernel** ([row 509](./509-rust-decision-contract.md)): the axis lock, the
  resistance past the last snap, the velocity projection and the snap choice are one pure function, compiled into the
  WebAssembly decision kernel. The bridge adapter captures the pointer and calls it per frame; it writes
  `--dx-gesture-x`, `--dx-gesture-y` and `--dx-gesture-progress` (0 to 1 toward the next snap, e.g. for a backdrop
  fade) and sets `data-gesture` and `data-gesture-snap`. Component Rust receives only start, commit and cancel; no Rust
  runs per frame. The same function runs as the kernel's test vectors.
- **Nesting is arbitrated by construction.**
  - The element's `touch-action` is generated from the axis (a vertical gesture gets `pan-x`), so a carousel keeps its
    native horizontal paging under vertically swiped cards.
  - Of nested gestures, the innermost whose axis matches the movement takes the drag.
  - Scroll-edge hand-off: a scrollable child inside a gesture on the same axis scrolls until its edge, then the gesture
    takes over. This fixes the class behind row
    [305](./305-side-drawer-scrolling-its-content-also-drags-the.md).
- **Accessibility is required.** An action snap needs a label, so a swipe-only action does not compile; the label is row
  [552](./552-components-copy-no-platform-state-declared-semantics-rule-types-colour-contract.md)'s non-empty `Label` type. The arrow key
  in its direction commits it on the focused element, announced through `aria-keyshortcuts`; a render slot gives
  optional visible buttons. The native desktop build, which has no page, works through the keys and buttons.
- **Engines, one API.** The kernel engine (pointer events and the kernel function) is the default: full control of
  resistance and the return to rest, which classification needs. The scroll engine (a scroll-snap container with the
  same snaps) is the candidate for the sheet family (Drawer, a Lightbox swipe to close); row 544 decides per use.
- **Pointer capture in Rust (Dioxus 0.8, checked 2026-12-01).** 0.8.0-alpha.4 adds pointer capture on `MountedData`
  (#6121, #6135, #6154). Once the library is on 0.8 (row [525](./525-dioxus-0-8-readiness-ledger.md)), the
  recogniser's capture may move from the bridge into Rust. Row 455 and this row re-check it when they open.
- **Slider and Resizable** share the recogniser but map the pointer's absolute position to a value instead of settling
  on snaps: a second mode of the same handle, not a second system.
- **Lightbox.** Its slide takes the snaps rest and Down ("Close") with `Settle::Leave`; the backdrop fades by the
  progress variable; a commit closes through row 546's flight, which captures the slide where the finger left it.
- **An A/B before each move of an existing drag** (owner 2026-12-01, [`decisions.md`](../decisions.md)): Toast,
  Drawer, the Carousel and the Lightbox keep their current drag next to the primitive's on the preview, behind a URL
  switch (row [443](./443-owner-measurement-kit-perf-recorder-and-impl-switch.md)'s `?dx-impl`); the old one is deleted
  only after the owner approves the A/B on their own devices. Classification, which has no drag today, needs none.
- **Proof.**
  - Kernel test vectors: axis lock, resistance, projection, snap choice.
  - Per-frame specs: a diagonal drag commits only its dominant axis; cards swipe vertically while the carousel still
    pages horizontally; a flick and a long drag settle the same; the scroll-edge hand-off; keyboard parity for every
    action; reduced motion (no travel, the commit still works).
  - The event-handler gate shows no per-move Rust handler.
  - Toast and Drawer move onto the primitive with their existing specs green.
- **Residue.** The OS edge gestures (iOS back swipe) cannot be overridden; one gesture per element per axis; the scroll
  engine's feel is less tunable; pinch to zoom is out of scope.
