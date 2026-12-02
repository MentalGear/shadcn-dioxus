---
id: 556
title: "Component breadth and flexibility: evaluate against current UI frameworks, then file the gaps (Image first)"
status: "FILED 2026-12-02 at the owner's word. It is picked up around the ports, when it becomes relevant…"
size: "M (inferred): two research lanes (the…"
area: components
updated: 2026-12-02
---

# Row 556: Component breadth and flexibility

## Item

Evaluate whether the component library has the breadth and flexibility for general-purpose use, against current UI
frameworks, and file a row for each gap that general use needs. The first plan is
[`component-completeness-plan.md`](../research/adaptive-layout-2026-12-02/component-completeness-plan.md).

**The evaluation.**

- **Reference systems:** SwiftUI and Apple's Human Interface Guidelines, React Aria and Spectrum 2, Base UI and Radix,
  upstream shadcn, MUI, Mantine, Fluent 2, Material 3 and Ark UI.
- **A coverage table by category:** actions, inputs, selection, collections, navigation, overlays, feedback, media,
  layout, data display, charts, chat. Each cell is full, partial or missing, with evidence.
- **Range of use:** whether our parts combine to cover typical apps (dashboard, settings, store, chat, media gallery,
  form-heavy admin).
- **Apple-class qualities** that are not components:
  - material tokens
  - the user's text size
  - safe areas
  - spring motion
  - reduced transparency and contrast
  - sheet detents ([row 544](./544-evaluate-scroll-driven-sheet-for-drawer-and-swipe-components.md))
  - gestures ([row 548](./548-public-gesture-primitive-an-axis-with-snap-points.md))
- **A verdict, then ranked gaps** in three tiers: needed for general use, expected at a polished level, niche or out
  of scope.

**Gaps already seen in the inventory of 2026-12-02** (the evaluation confirms or changes them):

- **Missing components:**
  - an Image primitive with a blurred preview that fades in on load (designed in the plan)
  - NumberField
  - TreeView
  - a file drop zone
  - Rating
  - a wizard Stepper
  - Tour
  - swipe actions on list rows
  - pull-to-refresh
- **The text compositor, to be added in the revision:** read as two gaps, a rich-text composer (an editor or a chat
  composer) and text-layout primitives (wrapping, clamping, measuring, a typography scale).
- **Layout** is not part of this row: it is row [555](./555-adaptive-layout-one-layout-of-views-decided-from-one-order.md).

The owner's words (2026-12-02): "around the rust port the other item for components flexibility and breath that we
started with previously".

## Status / trigger

FILED 2026-12-02 at the owner's word. It is picked up around the ports, when it becomes relevant (owner 2026-12-02:
"I meant when relevant"): as a lane alongside them, at the point where the ports reach the components it evaluates or
leave a lane free.

- The evaluation itself is research and touches no code the ports own.
- The gap rows it files take their place in the order when they are filed.
- The plan is revised before the lane starts: the text compositor is added, and the layout part points to row 555.

## Size

M (inferred): two research lanes (the reference systems, our own components) and one note. The gap rows carry their
own sizes.

## Detail

- **The Image primitive's design** (in the plan):
  - required `width` and `height`, so there is no layout shift
  - a blurred data-URI placeholder under a native `loading="lazy"` image, so the fade only ever plays on screen
  - one load state machine taken out of `avatar.rs`
  - no fade for an image already cached at hydration, or under reduced motion
  - a fallback slot on error
- **Its users:** Avatar, Lightbox, the photo wall, Attachment and Carousel. It may bear on
  [row 547](./547-justified-wall-swaps-the-closed-tile-for-its-placeholder.md); that is not assumed.
- **Existing building blocks:** `primitives/src/avatar.rs` (load states) and `primitives/src/activity.rs` (one shared
  viewport observer).
