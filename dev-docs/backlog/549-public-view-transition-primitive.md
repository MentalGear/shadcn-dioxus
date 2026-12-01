---
id: 549
title: "Public view-transition primitive: use_view_transition, one arbiter per document, the flight its first client"
status: "APPROVED 2026-12-01, after the ports and after row 456 (which rewrites the dialog's open path)…"
size: "M (inferred): the arbiter, the name…"
area: primitives
updated: 2026-12-01
---

# Row 549: Public view-transition primitive

## Item

Generalise row [546](./done/546-fly-in-through-view-transitions.md)'s flight into one public primitive,
`use_view_transition`, for any short, discrete state change that should morph rather than cut. The flight becomes its
first client. The bridge steps `start`, `land` and `reverse` already exist. This row widens them and adds what a
document-wide primitive needs:

- **One arbiter per document.** A document runs one view transition at a time, and a second `startViewTransition`
  skips the first. A transition that arrives mid-flight queues or merges; none is cancelled silently.
- **Minted names.** `view-transition-name` comes from a key the handle owns. Two equal names on the page would skip
  the whole transition, so a name cannot collide.
- **From the flight:**
  - Rust's state change runs inside the transition's update step (the flight's start and land handshake).
  - Reduced motion, an engine without the API and the native desktop build (no page) switch instantly.
  - The time bound means a stuck transition never blocks the page.

```rust
let vt = use_view_transition();
div { ..vt.name(item.id), .. }                         // shared element, keyed
button { onclick: move |_| vt.run(move || selected.set(id)) }
```

The owner's words (2026-12-01), asked whether view transitions could be a primitive and where else they could be
used: "I concur, but for already existing animation mechanism there must be a A/B test to the user (me) for approval
before it can be ported".

## Status / trigger

APPROVED 2026-12-01, after the ports and after row
[456](./456-port-3-ov-overlay-core-escape-dismiss-open-focus.md) (which rewrites the dialog's open path), next to row
[548](./548-public-gesture-primitive-an-axis-with-snap-points.md) (the public gesture primitive). **An existing
animation moves onto the primitive only after the owner approves an A/B of it** (see Detail). New uses with no
animation today need no A/B. When the row opens, check the then-current Dioxus first (row
[551](./551-drafting-user-and-llm-generated-ui-compiled-in-the-browser.md)'s Dioxus check), because 0.8 changes `rsx!`'s
expansion and the element model.

## Size

M (inferred): the arbiter, the name minting, the public handle, the flight's move, specs. Each further use is a row of
its own.

## Detail

- **The A/B before any move of an existing animation** (owner 2026-12-01). The old and the new mechanism ship side by
  side on the preview, switched by a URL parameter in the way of row
  [443](./443-owner-measurement-kit-perf-recorder-and-impl-switch.md)'s `?dx-impl` switch, with the demo naming both
  links. The owner compares them on their own devices and approves or rejects each one. The old mechanism is deleted
  only after the approval; a rejection keeps it and records why in the use's row. This applies to the flight's own
  move too, even though it should look the same.
- **Candidate uses, one row each.** A new use is one that has no animation today; one that replaces an animation that
  exists today is an A/B use.
  - List to detail: the email-client dashboard's row into its reading pane; a card into a dialog (the flight, beyond
    the Lightbox).
  - Reordering: sorting a Table, reordering a Tag Group, filtering or re-laying the photo wall. Each item gets a keyed
    name and moves to its new place.
  - Popover morphs: a Select or Combobox trigger into its list, a toolbar button into its menu.
  - Content swaps: the panels of Tabs and steppers.
  - The theme switch.
  - Page navigation on the docs site: pure CSS (`@view-transition { navigation: auto }`) if page loads are full
    navigations; through this primitive if the router swaps pages in place. Find which first.
  - The row's first step searches for every existing animation that one of these uses would replace (CSS
    transitions and keyframes on layout, FLIP code, `requestAnimationFrame` loops) and lists them as A/B uses.
- **Not for:** continuous input (drags, typing into a live filter, scroll-linked effects; these are row 548's), and
  overlapping animations in different parts of the page, until element-scoped view transitions ship. Confirm their
  status with a source.
- **Engines.** Support for same-document transitions and `view-transition-class` in Firefox and Safari is confirmed
  with sources and dates, not assumed; an engine without them gets the instant switch.
- **Proof.**
  - Unit tests of the arbiter: queue, merge, the time bound.
  - Per-frame specs:
    - two transitions requested back to back both run, neither skips;
    - two handles never mint the same name;
    - reduced motion switches instantly;
    - the flight's specs stay green after its move.
  - The owner's approval of each A/B, recorded in the use's row.
- **Residue:**
  - One transition at a time per page.
  - The page takes no pointer input during a transition, which the owner judged not a UX issue for the flight
    (2026-11-30).
  - Snapshots are images, so text in a morphing element can stretch mid-flight unless its CSS sets the sizing.
