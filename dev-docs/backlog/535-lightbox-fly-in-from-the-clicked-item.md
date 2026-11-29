---
id: 535
title: "The dialog family gets a lightbox fly-in: the clicked item grows into the modal's media and shrinks back, proven on the photo wall"
status: "BUILT for the modal Dialog, the part the Lightbox's version 1 uses; the rest of the dialog family…"
size: "M (inferred): four S to M parts."
area: primitives
js-grant: mounted=2
updated: 2026-11-29
---

# Row 535: a lightbox fly-in from the clicked item

## Item

The modal dialog family offers a lightbox motion: the clicked item grows into the media inside the open dialog, and on
close the media shrinks back to the item. The row's full text, with its construction, proof and residue, is on branch
`claude/sleepy-archimedes-f3i7ze` and reaches main with that batch.

## Status / trigger

BUILT for the modal Dialog, the part the Lightbox's version 1 uses; the rest of the dialog family comes after the ports.

**Grant.** `js-grant: mounted=2`: the construction reads the clicked item's and the dialog media's rectangles through
their `MountedData` (`get_client_rect`), one `onmounted` handle per element, which `scripts/check-hot-events.sh` counts
(the allowlist accepts one handle per mounted element, row 514). The owner granted the raise of
`primitives/src/dialog_flight.rs` from 0 to 2 on 2026-11-29 ("Grant the raise") and approved recording it on main
before the batch ("Yes, grant PR first").

## Size

M (inferred): four S to M parts.

## Detail

The grant is recorded on main ahead of the batch because a raise passes only against a grant row that is open at the
merge base (`scripts/lib/ratchet.py`).
