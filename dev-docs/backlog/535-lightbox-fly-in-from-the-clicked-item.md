---
id: 535
title: "The dialog family gets a lightbox fly-in: the clicked item grows into the modal's media and shrinks back, proven on the photo wall"
status: "SUPERSEDED for the Lightbox, the photo wall and the dialog demo by row 546 (2026-11-30, lane…"
size: "M (inferred): four S to M parts"
area: primitives
js-grant: mounted=2
updated: 2026-11-29
---

# Row 535: a lightbox fly-in from the clicked item

## Item

The modal dialog family offers a lightbox motion: the clicked item (a photo in the virtual grid) appears to grow into
the media inside the open dialog, and on close the media shrinks back to the item. Today the dialog fades and scales from
0.95 around its own centre, whatever was clicked. The effect belongs in the library (owner 2026-11-19, asked "Does the
effect belong in the library at all?": "yes"). The one construction is below.

## Status / trigger

SUPERSEDED for the Lightbox, the photo wall and the dialog demo by [row 546](./done/546-fly-in-through-view-transitions.md)
(2026-11-30, lane `flight-view-transitions`): the fly-in runs on same-document View Transitions, and this row's FLIP
(`primitives/src/dialog_flight.rs`, `use_lightbox_source`, `LightboxSource`, `DialogMedia`, the `data-dx-lightbox-*`
CSS) is deleted. Its two `onmounted` handles (the grant `mounted=2`) are freed. What stays open here is the fly-in for
the rest of the dialog family after the ports (owner 2026-11-29: "Keep both after the ports"), on row 546's
construction. The text below is the FLIP's record.

BUILT 2026-11-28 for the modal Dialog, in the batch of 2026-11-27. The owner approved the row 2026-11-19 ("yes"), ordered the
Lightbox before the Rust ports 2026-11-28 ("also put the lightbox before starting new rust porting work") and scoped it to
what the Lightbox component's version 1 (row 543) uses ("only lightbox v1 before the rust port, not the full version").

**Built (the modal Dialog only).** `primitives/src/dialog_flight.rs`: `use_lightbox_source()` returns a `LightboxSource`
(`Copy`); `source.attributes()` is spread on the clicked element (its `onmounted`, `data-dx-lightbox-source`,
`data-dx-lightbox-flying`); `DialogMedia { source, .. }` wraps the media inside `DialogContent`. `DialogContentModal`
provides its three-valued open state to the media (`dialog.rs`). On the entering frame the media reads the two rects with
`MountedData::get_client_rect` and writes `--dx-lightbox-dx/-dy/-scale` and `data-dx-lightbox-pose`; a pose that would land
after `data-open` is dropped (plain motion). A close re-reads the source rect: gone (zero size) clears the pose (plain
exit), moved updates it. `preview/src/components/dialog/style.css`: the transition of `translate` and `scale` on
`.dx-dialog-media` between the pose (`:not([data-open])`) and identity, under `prefers-reduced-motion: no-preference`;
the pose offsets are divided by the panel's entering scale (`--dx-dialog-enter-scale`, new, 0.95) because the media is
measured inside the scaled panel; the source item is hidden while the dialog is `[open]`. Themed `DialogMedia` and
`use_lightbox_source` in `component.rs`; the demo `variants/lightbox`. Bridge bytes 0, JavaScript 0, no new gate. The public
API gains exactly `dialog::{use_lightbox_source, LightboxSource, LightboxSource::attributes, DialogMedia, DialogMediaProps}`.
The source reaches the dialog as `DialogMedia`'s `source` prop (not a prop of `DialogRoot`), so `DialogRoot` and the themed
`Dialog` keep their props.

The native arm compiles the file without the browser-only items (`Pose`, `read_rect`, `place`, `refresh`, `use_flight` are `#[cfg(not(feature = "native"))]`), the rustdoc links the props field `DialogMediaProps::source`, and the demo builds the thumbnail's attributes with `merge_attributes`.

**The close targets the source the media has at that moment.** `DialogMedia`'s `source` may change while the dialog is open: a
lightbox hands each slide's media the source of its item only while that slide is the one shown. A media that has no pose
when the close starts (its source arrived after the entering frame) reads its own rectangle and the source's and places the
pose then (`place_on_close`, `primitives/src/dialog_flight.rs`), so the close flies into that item; a source that is gone or
has no size gives the plain exit. A media that hands its source on stops marking the old item as flying (the item shows
again), and one that gets a source it already holds a pose for marks it again. A source whose owning component is unmounted (a
virtual list drops the item) is skipped by `try_peek` and `try_write`, so the close is the plain exit. While a media places its
pose on the entering frame it holds the dialog's entering state (`DialogEntryState::hold`), so `data-open` waits for the pose
for up to about 120 ms and for two frames after it, and a heavy mount (a lightbox over a carousel) keeps the flight. The spec case is "a dialog opened with no
source closes into the second thumbnail it is handed while open" in `playwright/dialog-lightbox.spec.ts`; the demo
(`variants/lightbox`) has a second thumbnail and an "Open without a thumbnail" button for it. Row 543's Lightbox is the
consumer.

**The close builds on today's exit path with no change to it.** The modal arm's `data-closed` is set by
`use_dialog_open_driver` (`primitives/src/lib.rs:630`), whose exit wait is the animations on the dialog element itself; the
media's transition has the panel's duration, and by the end of the exit the panel is at opacity 0, so nothing of the media
is cut. `use_animated_open` (`lib.rs:898`) only holds the root `div` and is untouched. Row 456 keeps the flight if the
dialog still publishes `data-entering`, `data-open` and `data-closed`.

**Proven (release build, `playwright/dialog-lightbox.spec.ts`, 6 tests, 3 of 3 runs green):** open from the item by pointer
and by keyboard (the media's first transition frame is within a quarter of the travel of the item, the last at rest, the
distance never turns back, a transition runs, the item is hidden while the media is up); close back to it (the distance
never grows, the last frame is at the item, the item shows again in the frame the media goes); a source removed while open
(the media never comes within 85% of the travel of the stale rect, the pose is cleared); reduced motion (no translate, scale
or transition of them in any frame); rapid open and close (the close mid-flight finds a running transition, the media never
flies on away, one image in every frame, the media unmounts). Negative control (a scratch copy of the built site with
`transition: none !important` on the media): the two open cases, the close case and the rapid case fail 3 of 3 runs. The
removed-source and reduced-motion cases do not depend on the transition and pass in the control. Dialog, alert-dialog,
dialog-non-modal, overlay-entry-motion, sheet, drawer (all drawer files), popover, popover-non-modal, overlay-engine,
overlay-switch and popup-style-isolation specs pass on the same build (213 tests).

**Open until after the Rust ports.** The rest of the dialog family (AlertDialog, Sheet, Drawer, the modal Popover) has no
media registration. The photo wall cases (a source scrolled out of the window, the target rect clamped to the window,
Enter on the focused cell) are row 543's lane. A source of another aspect fits inside the source rect (`min` of the two
ratios) and does not morph its crop or its border radius. The panel's own fade runs while the media flies, so the media
is partly transparent in flight and the item is hidden from the pose on (the entering frame). A window resize while the
dialog is open leaves the close target at the rect measured at open (the source's own move is re-read). Firefox, Safari and
the desktop webview are unrun (row 153); on desktop `get_client_rect` is an IPC call and the pose is dropped when it
lands after `data-open`.

**Ordering evidence.** The close half builds on the dialog's exit path (`use_animated_open`, `primitives/src/lib.rs:897`).
Owner 2026-11-28: this row comes before the ports, and [row 543](./543-lightbox-component-slider-in-a-modal.md) follows it.
The close half does not rewrite that path. [Row 456](./456-port-3-ov-overlay-core-escape-dismiss-open-focus.md) rewrites it
(the exit wait and `use_animated_open`'s two placements) and keeps this row's fly-out working; this row's specs are part of
that row's proof.

Row [543](./543-lightbox-component-slider-in-a-modal.md) (the Lightbox component) is this row's first consumer, and the photo wall proof is shared: row 543 owns the photo wall change (`photo_wall/mod.rs`, `virtual-grid-photo-wall.spec.ts`) because the Lightbox replaces its dialog, so this row's lane ends at the capability and its photo wall specs are written in 543's lane.

Before the ports this row builds the fly-in on the modal Dialog only, the part the Lightbox's version 1 (row 543)
uses; the rest of the dialog family comes after the ports (owner 2026-11-28: "only lightbox v1 before the rust port,
not the full version").

## Size

M (inferred): four S to M parts

## Detail

**Size parts.** Rect math and media-pose recipe (S), theme recipe (S), photo-wall wiring (S), specs (S to M).

**Prior art.** No existing row or note covers a shared-element transition, a lightbox, a zoom or hero transition, FLIP or
the View Transitions API (searched `dev-docs/backlog/`, its `done/` and `dev-docs/research/`, 2026-11-19). The owner said yes 2026-11-19.

**The demo the owner means.** `preview/src/components/virtual_grid/variants/photo_wall/mod.rs`: the 90,000-photo wall in
two layouts (the two-axis `VirtualGrid` of 128 px cells, `mod.rs:379`; `VirtualJustifiedGrid`, `mod.rs:354`).
Clicking a cell, or Enter or Space on the focused one, calls `open_photo(index)` (`mod.rs:296`): it sets `selected` and
`preview_open`, and a plain `Dialog` (`mod.rs:469`) shows the photo at its real aspect ratio. The cell image sits
`object-fit: contain` on a 6 px mat, or `cover` behind a switch; thumbnail and full image are the same generated
`data:image/svg+xml` `<img>` (`photo_src(index)`), so nothing is fetched. `gallery` (5,000 items, no click) is not it.

**The decision taken apart.**
- *Settled by existing rules.* Where it lives: a capability of the dialog family (the primitive owns the open state, the
  delayed `data-entering` and the exit hold), not a new component. Reduced motion: every motion sheet answers it
  (`dialog/style.css:52`, `dx-components-theme.css:969`), so the effect is absent under it. Rust first: nothing here
  needs a browser API the bridge lacks (below). No new `@starting-style` (row 516 removed it, `primitives/src/lib.rs:629`).
- *Settled by evidence.* A View Transition is the wrong mechanism here (below); FLIP as one CSS transition is cheaper.
- *Answered by the owner.* The library wants the effect (2026-11-19, "yes"). Left for the build: whether it ships as a
  primitive capability, as the construction below has it, or stays a documented recipe in the photo-wall demo only.

**Today's motion, read from the source.** `use_dialog_open_driver` (`primitives/src/lib.rs:629`) returns
`Closed`, `Entering` (the first rendered frame, a frame before `data-open`) and `Open`; the panel's entry is a
transition of `opacity` and `scale` (`dialog/style.css:29`), the exit is played while the dialog is still modal, and
`use_animated_open` (`lib.rs:897`) holds a popover-based overlay for its animations. Constraints: `check-motion-gating`
(no ungated loops or ticks; a transition is not one), `check-infinite-animations` (reduced-motion replacement for
`infinite`), `check-anchored-keyframes` (no `transform` in an anchored keyframe: this uses a transition, not a keyframe).
Row 523 (the same transition construction for edge and floating overlays) is the neighbour and does not conflict.

**The bridge.** It has no animate verb (`Method` at `bridge/mod.rs:267` is `showModal`, `close`, `scrollTo` and similar;
`Prop` at `:357` reads styles, attributes and offsets). A rectangle is read with Dioxus's own `MountedData`
`get_client_rect` (used in `slider.rs:1093`, `navigation_menu.rs:428`), which the bridge doc names as the first choice
(`bridge/mod.rs:51`). So the construction spends no bridge bytes, adds no behaviour (`check-bridge-behaviours` untouched)
and no JS (`check-js-volume` does not rise); the decision kernel is not involved.

**The virtual grid.** Cells are mounted by window only (docs `virtual_grid/docs.md:126`): the active cell is always
rendered, but a clicked cell the user scrolls away from, or a re-created node, can be gone when the dialog closes. The
photo wall's cell and image are plain rsx with no stable element handle, so the source rect must be read at open and
re-read at close, and the close needs a stored fallback.

**Web research (fetched 2026-11-19, generic client; saved under the scratchpad `web/` copies).**
- View Transitions, same document: MDN marks `Document.startViewTransition()` and `view-transition-name` "Baseline 2025,
  newly available, since October 2025" (https://developer.mozilla.org/en-US/docs/Web/API/Document/startViewTransition).
  Per engine (Chrome 111, Safari 18, Firefox 144) from knowledge, not re-extracted: MDN's table renders in script.
  Chrome's guide states Chrome 111 and the feature-detect fallback `if (!document.startViewTransition)`
  (https://developer.chrome.com/docs/web-platform/view-transitions/same-document).
- A `view-transition-name` must be unique per rendered element; a duplicate rejects `ready` and skips the transition, and
  the update callback still runs (MDN `view-transition-name`; spec https://www.w3.org/TR/css-view-transitions-1/). Fine for
  a grid if only the clicked item carries the name at the click, but the name must be moved on every open.
- The spec captures the whole document (the view-transition layer paints above the top layer) and, while rendering is
  suppressed, all pointer hit testing targets the document element: a full-page snapshot and a window with no input, which
  a modal that must take a press on its first frame (row 516's `data-entering` rule) does not want. A new
  `startViewTransition` skips the active one (`skipTransition()` abort), so it does not reverse mid-flight. Reduced motion is
  the author's media query on the `::view-transition-*` pseudo-elements (Chrome guide).
- FLIP (first, last, invert, play): from the platform as known, not re-checked; it needs two rect reads and a transform
  transition and works in every engine and on desktop webviews.

**The one construction: FLIP as a CSS transition on the dialog's media, driven by the existing open state.**
- *API a user writes.* a `LightboxSource` handle that the trigger registers on its element (`onmounted` stores its
  `MountedData`) and passes to the dialog, and a `DialogMedia` wrapper around the `<img>` that carries the pose. Without a
  registered source nothing changes.
- *Mechanism.* At open, Rust reads the source rect and the media's own rect (two `get_client_rect` calls) and writes
  `--dx-lightbox-dx`, `-dy` and `-scale` on the media through its inline style. The media's rule transitions `translate`
  and `scale` from that inverted pose (while `data-closed` or `data-entering`) to identity (`data-open`), on the same
  `--dx-overlay-duration` tokens. The media stays `visibility: hidden` until the vars are set (placement is one-shot, so
  invisible-until-placed is allowed by `js-interop.md`'s deadline table, the before-paint row, option G). The cell's image
  is hidden for the flight so there is one image, not two. Because it is a transition, a close mid-entry reverses it.
- *Why not View Transitions.* One document-wide snapshot, no input during it, no mid-flight reversal, a name to move per
  open, and `startViewTransition`'s update callback would have to await the executor's `showModal()`. FLIP reuses the
  delayed open state the family already has and needs nothing from the page.
- *Absent source, or reduced motion.* No registered source, a failed read, `prefers-reduced-motion`, or the native
  arm: no vars are written, the pose is identity, and the existing fade-and-scale runs. The recipe sits under
  `@media (prefers-reduced-motion: no-preference)`, (the same shape as the stylesheets' reduced-motion replacements).
- *Close after a scroll.* Re-read the source rect at close. If the node is gone or its rect is outside the grid window, the
  media does not fly to a stale place: it falls back to the plain exit (fade and scale), and the grid is not asked to
  scroll back. The target rect is clamped to the window so a half-visible cell shrinks into its visible part.
- *Focus and scroll lock.* Untouched: the dialog already restores focus to the opener and locks scroll in
  `use_dialog_open_driver` and `DialogContent`'s scroll lock. The source rect is read before the lock changes the layout
  (the scrollbar gutter baseline already prevents a shift), and the close's rect read happens before focus returns.
- *Cost.* Bridge bytes: 0. Gates: none new; one spec rule that the lightbox recipe uses `translate`/`scale` transitions only.
- *Desktop and native.* The desktop webview runs the same CSS and `get_client_rect` is an async IPC call there, so the
  media stays hidden until the reply (an extra frame or two at open, never a flash); web-verified, desktop inferred
  (`js-interop.md`, "Desktop and mobile caveats"). The Blitz arm has no `<dialog>` and no page: it gets the plain motion.

**Residue.** The visible photo is the image inside a letterboxed mat: `contain` and `cover` differ from the dialog's
aspect-ratio box, so the pose must come from the visible photo rect (the demo knows `aspect(index)`), and `cover` needs a
clip-path or a size crossfade or it distorts at scale. Border radius morphs only through a size-independent crop.
The dialog panel's overflow could clip a media that starts outside it (to check; it sets `overflow-y: auto` only for the
keyboard band, `dialog/style.css:166`). A second image during the flight is a cost with large photos. Firefox, Safari and the
desktop webview are unrun here (row 153). The row 516 lesson applies: a close mid-entry must reverse, never snap.

**Proof.** This row's lane proves the capability on a dialog demo with one source item, with specs in `playwright/`:
open from the item (the media's first frame is at the item's rect, the last at the dialog's); close back to it; a source
removed while the dialog is open (plain exit, no flight to a stale rect); `prefers-reduced-motion: reduce` (no translate
or scale transition on the media); rapid open and close (reversal, no snap, one image). The photo wall cases (close after
scrolling the source out of the window, keyboard open with Enter on the focused cell) are written in row 543's lane,
which owns `photo_wall/mod.rs`. The timing specs run on a release build only (`agent-rules/build-and-fast-loop.md`); the install smoke
runs if `DialogContent` or its `style.css` change (`registry-install-smoke: OK -- N/N`).
