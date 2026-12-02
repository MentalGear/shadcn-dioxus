---
id: 555
title: "Adaptive layout: one Layout of Views, decided from one summon order, evaluated before it is built"
status: "FILED 2026-12-02 at the owner's word. Nothing is built. Before any build step: 1. The owner…"
size: "XL (inferred): the evaluation programme…"
area: primitives
updated: 2026-12-02
---

# Row 555: Adaptive layout, one `Layout` of `View`s

## Item

Pick up the adaptive-layout design of 2026-12-02 and carry it to a built primitive. The design is
[`design.md`](../research/adaptive-layout-2026-12-02/design.md) (round 4), with its evidence in the same folder
([index](../research/adaptive-layout-2026-12-02/README.md)).

**What it is.** One global, by-construction answer to adaptive layout:

- an email app with three columns on a desktop that becomes a navigable stack on a phone
- horizontal, vertical and mixed (nested) arrangements
- side panels that become overlays

**How it decides.**

- A `Layout` (the only decider) holds `View`s and geometry-only `LayoutRow` and `LayoutColumn` groups.
- It shows the longest prefix of one order whose minimum sizes fit its container. The order is the
  most-recently-summoned-first linear extension of the dependency order.
- Views may declare variants (beside or under, full or rail, group or summary), so more space never removes a view.
- On the web, Rust renders the per-state container-query rules, so the platform decides only the size and the first
  paint is correct without script.
- Hidden views stay mounted.
- `ViewBack` goes up one level.
- Focus never rests in a view that is not shown.

The owner's words (2026-12-02): "lets put into the backlog to pick up the layout-view design".

## Status / trigger

FILED 2026-12-02 at the owner's word. Nothing is built.

**Before any build step:**

1. The owner approves round 4 of the design.
2. The owner approves §9's pre-registered pass marks.
3. The owner answers the two open questions in §9.4:
   - a human reviewer
   - accounts for the real-app check

**Then the evaluation programme (§9.3):**

1. platform spikes
2. hand proofs
3. an independent oracle and the exhaustive check
4. blind designs and the solver advocate
5. the real-app corpus
6. the head-to-head on wasted space
7. the red team
8. the user study, only if the head-to-head fails

**Then the build rows of §8:**

- A: the primitive
- B: the email client
- C: the Sidebar
- D: an IDE-style demo
- E: motion, after rows [549](./549-public-view-transition-primitive.md) and [548](./548-public-gesture-primitive-an-axis-with-snap-points.md)
- F: rename `data_view::View` to `DerivedView`

Each build row is split into its own row when the evaluation passes. A step whose result overturns the design (§9.3,
last column) returns it to the owner before anything is built. The row's place in the order is not yet set.

## Size

XL (inferred): the evaluation programme is about 1–2 weeks of lane work without the user study, and build row A alone
is L.

## Detail

- **Current code it replaces** (row B and row C):
  - The email client (`preview/src/dashboard/views/email_client/`) decides visibility in three places:
    - the `read_open` flag
    - the viewport media queries at 720px and 900px
    - the Sidebar's `is_mobile` viewport signal at 768px
  - It also hand-builds `scroll_memory.rs`.
- **Prior work and reviews:** [`prior-work.md`](../research/adaptive-layout-2026-12-02/prior-work.md) and four
  independent reviews ([1](../research/adaptive-layout-2026-12-02/review-1.md),
  [2](../research/adaptive-layout-2026-12-02/review-2.md), [3](../research/adaptive-layout-2026-12-02/review-3.md),
  [4](../research/adaptive-layout-2026-12-02/review-4.md)).
- **Proof** is §9.3 of the design note; its first row (pre-registration) is the owner's.
