---
id: 547
title: "Photo wall, justified layout: the tile a Lightbox closes onto keeps its photo, never its placeholder"
status: "BACKLOG, filed 2026-11-30 from row 546's lane, which saw it while writing…"
size: "S (inferred): the justified wall's…"
area: components
updated: 2026-11-30
---

# Row 547: the justified wall keeps the closed tile's photo

## Item

On the photo wall's justified layout (`/component/virtual_grid/`, the `photo_wall` demo), closing the Lightbox
replaces the photo of the tile the dialog closes onto with its placeholder `<img>`. This happens on the plain close as
well as on the close flight. On the flight it shows up mid-flight: the flight's live end element leaves, so the ghost
loses its landing box. The grid layout does not do this. Once the dialog closes, the tile shows the photo it showed
before the open.

## Status / trigger

BACKLOG, filed 2026-11-30 from row [546](./done/546-fly-in-through-view-transitions.md)'s lane, which saw it while writing
`playwright/flight.spec.ts`. That spec's justified case asserts only that the close flight starts at the slide, because
of this defect. The cause is not yet found and the work is not started. It is a defect of shipped code (row 543's photo
wall), so it does not wait for the ports.

## Size

S (inferred): the justified wall's image state across a dialog close, and the spec's landing assertion.

## Detail

- **Find first** why the justified layout's tile re-renders its placeholder on close: a remount (a key that changes
  with the dialog's state), a lost `loaded` flag, or a measure pass that re-lays the row out.
- **Proof.**
  - `flight.spec.ts`'s justified case asserts the landing, the same as the grid case: the close flight's group ends on
    the tile's box.
  - Every frame after the close shows the tile's photo, never its placeholder.
  - A negative control: the assertion fails at the head that files this row.
