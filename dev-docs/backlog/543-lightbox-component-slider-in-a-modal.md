---
id: 543
title: "A Lightbox component: a Dialog around a Carousel, with the fly-in of row 535, fed by a list of items"
status: "BUILT 2026-11-29 (version 1), in the batch of 2026-11-29. Approved by the owner 2026-11-21 (\"ok\")…"
size: "M (estimate): the generic composition…"
area: components
js-grant: bytes=514732
updated: 2026-11-29
---

# Row 543: A Lightbox component

## Item

The library gets a `Lightbox`: a modal that shows one item of a list at a time and pages through the list with previous
and next, arrow keys and swipe, with a counter and an optional caption. The fly-in of [row 535](./535-lightbox-fly-in-from-the-clicked-item.md)
is optional: the shown item grows out of the clicked one and shrinks back into it. The data comes in as a list plus a
render callback for one item, so the content is not limited to images. Owner 2026-11-21, asked "should we also add a
lightbox component ? basically just a slider in a modal with the optional fly-in / out activated and a data input for the
content of the lightbox ?": yes, as a thin composition, filed as this row with zoom and a thumbnail strip as explicit
non-goals ("ok").

## Status / trigger

The fly-in moved to [row 546](./546-fly-in-through-view-transitions.md) on 2026-11-30: `Lightbox { flight }` takes a
`use_flight()` handle (`flight.source(index)` on each thumbnail) instead of `fly_in`, each slide is a `FlightTarget`
whose `ready` is the carousel's `use_carousel_positioned()` (row 545), and the photo wall passes its handle the same
way. The `fly_in`, `LightboxSource` and `DialogMedia` named below are the version-1 record.

BUILT 2026-11-29 (version 1), in the batch of 2026-11-29. Approved by the owner 2026-11-21 ("ok"), ordered before the Rust ports
2026-11-28, and limited to version 1 then ("only lightbox v1 before the rust port, not the full version"); the non-goals of
version 1 (zoom, a thumbnail strip, video, deep links, swipe-to-dismiss) come after the ports, each as its own row when
the owner asks for it.

**Built.** `preview/src/components/lightbox/{component.json,component.rs,mod.rs,style.css,docs.md}` and the demos
`variants/{main,cards,many}` (a thumbnail gallery with the fly-in, a card list whose items are not images, 90,000 numbered
items). `Lightbox<T>` is a themed `Dialog` around a themed `Carousel` with `CarouselVirtualContent`; `LightboxContext<T>`
carries the items, the render and caption callbacks, `fly_in` and the index to `LightboxCounter<T>` and `LightboxCaption<T>`.
Props: `items`, `render_item`, `caption`, `open`/`default_open`/`on_open_change`, `index`/`default_index`/`on_index_change`,
`fly_in`, `label`. The encoding of `open` and `index` is the family's `ReadSignal<Option<_>>` (row 540 has not landed).
A keyboard open focuses the carousel's scroller (`initial_focus` with a selector), so the arrow keys page and Escape closes
from one open; the panel sets `--dx-dialog-enter-scale: 1` inline, so the media flies in the panel's own coordinates and the
close pose is exact. The photo wall (`virtual_grid/variants/photo_wall`) replaces its preview dialog with the Lightbox over all
90,000 photos: each tile is a component (`GridPhoto`, `JustifiedPhoto`) that registers its image as the fly-in source of its
index in a map, `fly_in` reads the map, and the wall behind the lightbox follows the slide (the justified grid through its
`active` signal, the two-axis grid through the page's existing jump script).

**`fly_in` is a callback from an index to a source**, not the single handle of the sketch: the media of the slide shown gets
`source = fly_in(index)` and the others get none, so the close flies into the item of the slide shown.

**Primitive edits the build needed** (this row said "no primitive changes"; each is needed by version 1 and adds no public
item, so `primitives/public-api.txt` does not change):
- `CarouselVirtualContent` created after hydration narrows on its first render. A crate-private `hydrated` flag
  (`primitives/src/hydrated.rs`) is set by the first post-mount effect of a windowed carousel or a dialog root; `mounted`
  starts from it, and the alignment effect also runs on its first windowed pass. A carousel rendered during hydration still
  renders the full list, so the server markup matches. Without it a Lightbox over 90,000 items built 90,000 slides on open.
- A non-looping windowed list steps by the plain difference when the selection jumps: the shortest way round the end aimed
  before the first slide for a jump to the last one (`virtual_content.rs`, the paging effect).
- `DialogMedia` (`dialog_flight.rs`, row 535): the media follows the dialog's open state whether or not it holds a source;
  a media with no pose at the close places it then (`place_on_close`); a media that hands its source on stops hiding the old
  item; a source whose owning component is unmounted is skipped (`try_peek`/`try_write`), where writing it panicked the page.

## Size

M (estimate): the generic composition (S to M), the photo wall and demo change (S), specs for the gesture, focus and
close-to-current-item cases (M, the larger part).

## Detail

**Composition, not a new primitive.** `Lightbox` is a themed component that renders the themed `Dialog`
(`preview/src/components/dialog/component.rs`) around the themed carousel
(`preview/src/components/carousel/component.rs:148`, `CarouselVirtualContent`) and adds the counter, caption and the
fly-in wiring of row 535. It declares both as component dependencies in its `component.json`, as `dialog` does for
`button` and `icons` (`preview/src/components/dialog/component.json:12`, `componentDependencies`). Files a lane creates:
`preview/src/components/lightbox/{component.json,component.rs,mod.rs,style.css,docs.md}` and `variants/` (a gallery of
thumbnails; a card list whose items are not images), plus the photo wall change below. The primitive edits the build needed are listed under Status; row 535
owns the fly-in's primitive part.

**What the source gives (anchors as of the build; the line numbers of the sketch below moved).**
- Dialog: `open: ReadSignal<Option<bool>>` and `on_open_change: Callback<bool>` on the themed `Dialog`
  (`component.rs:29`, `:37`) and on the primitive `DialogRoot` (`primitives/src/dialog.rs:157`). There is no trigger part;
  a caller opens it from its own handler. Close paths: the corner X (`DialogClose`, `ctx.set_open(false)`,
  `component.rs:146`), Escape and a backdrop press. Escape is the native `<dialog>`'s `cancel`, routed through state by
  `use_dialog_close_sync` (`dialog.rs:565`); the backdrop press goes through the dismiss core
  (`Policy::NATIVE_BACKDROP`, `dialog.rs:576`); the focus trap is `showModal()`'s own. `initial_focus` and `final_focus`
  place focus (`component.rs:46`, `:51`).
- Carousel: `value: ReadSignal<Option<usize>>` controls the selected slide and `on_value_change: Callback<usize>` reports
  every change (`primitives/src/carousel/root.rs:20`, `:69`), resolved by `use_controlled` (`root.rs:191`); an effect scrolls
  the track to a changed index (`root.rs:323`). `use_carousel().selected` reads it from inside (`nav.rs:133`). The root's
  `onkeydown` pages on ArrowLeft and ArrowRight (`root.rs:485`), so the keys work while focus is inside the root.
  `CarouselVirtualContent<T>` takes `items: ReadSignal<Vec<T>>` and `render_item: Callback<(usize, T), Element>` and keeps
  `2 * radius + 1` slides mounted (`virtual_content.rs:15`, `:19`, `:44`); it renders every item on the server and on
  the first client render and narrows afterwards. A mouse or pen drag pages the track; touch scrolls natively
  (`content.rs:11`).
- The photo wall (`preview/src/components/virtual_grid/variants/photo_wall/mod.rs`): `open_photo(index)` (`:296`) sets
  `selected` and `preview_open`; a plain `Dialog` (`:469`) shows one `<img>` with a title and description and has no
  previous or next. The Lightbox replaces it.
- Gestures: no pinch, double-tap or zoom gesture exists in `primitives/src` (the only pinch mention is
  `keyboard_inset.rs:41`, which suspends its logic while the page is pinch-zoomed). The Drawer has a pointer
  drag-to-dismiss on its panel (`drawer.rs:214`, `drag_axis`): it gates where a drag may start (not on an interactive
  descendant) and hands a browser-claimed pan back as a snap-back (`drawer.rs:63`), with `touch-action: pan-x` on a
  bottom drawer so the browser keeps the orthogonal axis (`drawer/style.css:135`). It does not exist on the Dialog, so
  the Lightbox has no dismiss drag unless it builds one.
- No Carousel inside a modal Dialog is demonstrated or specced anywhere (no carousel spec or variant mentions a
  dialog); the first one is this row's proof.

**API a user writes (sketch).** The item type is a generic parameter carried by the context, as rows
[536](./536-generic-components-check-value-types-at-run-time.md) and [540](./540-one-controlled-prop-type.md) require, so
a part with another type fails to compile and nothing downcasts:

```rust
Lightbox::<Photo> {
    items: photos,                         // ReadSignal<Vec<Photo>>
    render_item: |(i, p): (usize, Photo)| rsx! { img { src: p.url, alt: p.alt } },
    caption: |(i, p): (usize, Photo)| p.caption,  // optional
    open: open(), on_open_change: move |o| open.set(o),
    index: index(), on_index_change: move |i| index.set(i),
    fly_in: Some(fly_in),                  // optional: Callback<usize, Option<LightboxSource>>, the source of an item
}
```

`LightboxContext<T>` holds the items and the render callbacks; the counter and caption parts read it, so a part of the
wrong `T` has no context. `open` and `index` use the controlled-prop encoding the family has when the lane starts: the
`ReadSignal<Option<_>>` of `Dialog` and `Carousel` today, or `Controlled<T>` if row 540 landed first. The Lightbox adds
no third encoding. The index is controlled by the caller so the grid can follow it (below).

**Version 1.** Previous and next buttons, arrow keys, swipe on touch and drag on mouse and pen (the Carousel's), a counter
("3 / 90 000"), an optional caption, close by X, Escape and backdrop press. The fly-in is optional: with a registered
source the shown item opens from the clicked one and closes into the item of the slide currently shown, and without a
source, with a source that is not on screen at close, or under reduced motion, the plain exit runs (row 535's rule).
Large lists mount through `CarouselVirtualContent`, so the DOM keeps about 21 slides.

**The four hard parts and their constructions.**
1. *Closing to a different item.* The Lightbox reports the current index through `on_index_change`, so the caller always
   knows the shown item. The photo wall passes `index` back into the grid's active cell, which the grid keeps rendered
   even outside its window (`virtual_grid/docs.md:126`); the fly-in's close re-reads that cell's rect and, when the cell
   is not mounted or outside the grid window, falls back to the plain exit (row 535). One index, owned by the caller.
2. *Gestures.* One owner per axis. The horizontal axis belongs to the Carousel (native scroll on touch, its drag on
   mouse and pen); the Lightbox sets no `touch-action` and no pointer handler on the panel, so nothing competes. Version 1
   has no swipe-to-dismiss: closing is X, Escape and backdrop press. A later vertical dismiss would reuse the Drawer's axis
   gate and `touch-action` split (`drawer.rs:214`, `drawer/style.css:135`); it is not built here.
3. *Focus and keys.* The arrow keys page only while focus is inside the Carousel root (`root.rs:485`), and `showModal()`
   traps focus in the dialog and keeps Escape (`dialog.rs:565`). The Lightbox sets `initial_focus` to the Carousel root so a
   keyboard open lands where the arrows work, and leaves `final_focus` to the Dialog's default (the opener). Escape closes
   the Lightbox even from a slide; the specs prove both keys from one open.
4. *Image loading.* During the fly-in the media shows the item the grid already has (the thumbnail, the same element size),
   and the full image replaces it when it has loaded. `render_item` receives the item and decides which source it uses; the
   Lightbox does not fetch. In the photo wall both are the same generated `data:` URL, so the swap is a no-op there; a
   demo with a separate thumbnail proves the swap.

**Non-goals of version 1.** Pinch and double-tap zoom: no pinch or zoom gesture exists in the primitives, so it is a
gesture engine of its own. A thumbnail strip: a second selector over the same index, deferred until the first
version is in use. Video: the render callback can return anything, but playback and its controls are not designed here.
Deep links: a URL per slide needs router integration the library does not have for overlays. Swipe-to-dismiss: see part 2.

**Dependencies.** Row 535 supplies the fly-in capability (the source handle and the media pose) and is built before this row
and before the ports (owner 2026-11-28).

**Photo wall.** Row 543 owns the photo wall change (`photo_wall/mod.rs` and `virtual-grid-photo-wall.spec.ts`): the
Lightbox replaces the preview dialog and the cell registers its source. Row 535's lane ends at the capability.

**Proven (release build of the tree, `playwright/lightbox.spec.ts` 15 tests, `virtual-grid-photo-wall.spec.ts` 15 tests
(4 new, the others adjusted to the Lightbox), `dialog-lightbox.spec.ts` 7 tests (1 new); each of the three files 3 of 3 runs
green, 111 of 111, one worker; the fly-in cases 12 of 12 more).** The cases:
- open from an item with its counter and caption; previous and next buttons with the counter and caption; a keyboard open
  lands on the carousel, the arrow keys page and Escape closes from one open; Tab never reaches the page behind; the corner
  button and a backdrop press close; a mouse drag and a touch swipe (CDP touch events) page.
- the card list (items that are not images): captions, no pose, no fly-in.
- 90,000 items: opens on the first, the middle and the last item with at most 21 slides mounted and the counter right; paging
  from the middle moves the counter and keeps the window small.
- fly-in: opening grows the slide out of the pressed item (the first frame at the item, a transition runs, one image visible);
  closing after paging flies into the item shown, not the item opened (the last closing frame at that item, the item opened
  visible again); reduced motion (no translate, scale or transition of them in any frame).
- photo wall: Enter opens the lightbox on the active photo and the arrow keys page; the grid layout closes into the tile of
  the photo shown (the wall followed the slide); a tile scrolled out of the window exits plainly (the media never comes within
  85% of the travel of the stale rect; the page does not panic); the justified layout follows the slide and closes into its tile.
- `dialog-lightbox.spec.ts`: a dialog opened with no source closes into the second thumbnail it is handed while open.
- Neighbours on the same build (396 tests, all green): `carousel*` (13 files), `dialog`, `dialog-non-modal-aria-and-dismissal`,
  `alert-dialog`, `overlay-entry-motion`, `sheet`, `component-catalog`, `popup-style-isolation`, `virtual-grid`,
  `virtual-grid-justified`, `virtual-grid-modes`.
- Unit tests: `LightboxContext<T>` is a context of its own `T` and not of another (`component.rs`, an ambiguity assertion that
  does not compile when a context of one type is a context of another; a planted impl makes `cargo test` fail with E0283),
  and the counter's grouping. `cargo test -p dioxus-primitives -p preview`: 1289 + 153 + 193 passed. Clippy of both crates
  with `--cfg dx_repo_lints` and `-D warnings`: clean. `registry-install-smoke --only lightbox`: OK, 1/1.
- The public API snapshot is unchanged (`check-public-api`: OK, 4163 items). JavaScript added: none; bridge bytes: none; the
  photo wall keeps its two `document::eval` sites (the jump script is called from one function now).

**CSS budget.** The lightbox sheet adds 557 B to every page's stylesheet bytes (101 existing pages, e.g.
`component/virtual_list` 464,597 to 465,154), and the new page `component/lightbox/index.html` is 458,475 B. The owner
granted the raise (2026-11-29: "Grant, from merged build"): the front matter's `js-grant: bytes=514732` is the summed
raise (101 x 557 + 458,475), and once it is on main, `scripts/check-output-budgets.css.budgets.tsv` takes the values of
the release build of the merged batch of 2026-11-29 through `--update-baseline --allow-raise "row 543 ..."`. The JS volume, hot-event and bridge ratchets do not rise.

**Residue.** The Carousel inside the modal Dialog works with the focus hand-off through `initial_focus` and no change to the
Carousel root; the arrow keys page under the dialog's focus trap. The Carousel's virtual window re-anchors only once a
gesture is over, so a jump far from the current slide shows the window's re-centre. The carousel positions itself on the
opened slide after its first render (its selection clamps to the first slide until the slides register), so a Lightbox
opened at another index renders the first slide for a frame behind the entering state. The fly-in's cover and contain
mismatch of row 535 applies to the first frame. The media holds the dialog's entering state for up to about 120 ms while it
places its pose; a placement that takes longer gives the plain fade. On a Dialog whose panel scales (the default panel), a
pose placed at the close lands within a few pixels of the item (the Lightbox panel does not scale, so it is exact).
The `fly_in` lookup returns the source of an item, so a caller keeps a map from index to source (the gallery and the photo
wall each write one; a helper for it is a candidate for a later version). Firefox, Safari and the desktop webview are
unrun (row 153).
