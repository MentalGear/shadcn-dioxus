# Changelog

Changes that affect people who use the library, for changes from the first release on. No release has happened yet, so the entries
below are collected under "Unreleased" and move under a version heading at the first release.

## Unreleased

### Added

- **A `Lightbox` component: a modal that pages through a list, with an optional fly-in.** `Lightbox::<T> { items,
  render_item, caption, open, on_open_change, index, on_index_change, flight }` is a `Dialog` around a `Carousel` with
  previous and next buttons, arrow keys, swipe and drag, a counter (`3 / 90 000`) and an optional caption; it closes with
  the corner button, Escape or a press on the backdrop. The content is whatever `render_item` returns, so a slide need not
  be an image, and a list of tens of thousands keeps about twenty-one slides in the page. `flight` takes a `use_flight()`
  handle whose `source(index)` is spread on each thumbnail: the pressed thumbnail flies into its slide, and the slide shown
  flies back into its own thumbnail at the close.
  Not in this version: zoom, a thumbnail strip, video, deep links, swipe-to-dismiss.
- **The dialog flies a clicked item into it and back, on the browser's View Transitions.** `use_flight()` makes a handle
  for a collection; spread `flight.source(item)` on each item, pass `flight: flight.at(item)` to the `Dialog` (or
  `DialogRoot`) and wrap what the item becomes in `FlightTarget { flight, item, ready, .. }`. The item and the target share
  the name `dx-flight` for the flight only, and the browser flies and cross-fades their own pixels above the dialog, so a
  cover-cropped square tile morphs into a photo of another aspect. The open keeps the page on screen until the target is
  `ready` (at most 300 ms); a close during the entry plays the flight back; a later close flies to the source of the item
  shown then. No View Transitions, reduced motion, an item that is not on screen and the native arm keep the dialog's own
  fade. While a flight runs (about 300 ms) the page takes no pointer input.
- **`use_carousel_positioned()` says when a carousel's scroller rests at the selected slide.** It reads `false` until the
  carousel's first positioning has run and `true` from then on, on `CarouselContent` and `CarouselVirtualContent` alike;
  the root carries the same state as `data-positioned`. A modal that holds its entry until the slide is in view (the
  Lightbox's flight) reads it as its target's readiness.

### Changed

- **A `CarouselVirtualContent` created after the page has hydrated renders its window on the first frame.** Until now every
  one rendered its whole list first and narrowed afterwards; one that mounts later (a lightbox opened by a click, a route
  navigated to on the client) has no server markup to match and now starts windowed around the selected slide. One rendered
  during hydration still renders the full list, so the markup matches the server's.
- **A windowed `CarouselVirtualContent` that does not loop jumps to a far slide by the plain difference.** A jump from the
  first slide to the last aimed before the first slide.
- **The chart tooltip escapes the chart box.** `ChartTooltip` is now the Tooltip's content layer on the top layer, anchored
  to one invisible point element that slides between data points, so a small chart no longer squeezes it and a clipping
  or scrolling ancestor no longer cuts it; it flips at the viewport's edge instead of the chart's, closes on Escape
  wherever focus is, and a closed tooltip has no element (it is removed after its fade-out). On a browser without CSS
  anchor positioning it sits beside the data point and jumps from point to point. `data-side-x` and `data-side-y`
  exist only in the opt-out below. Set the new `allow_escape_view_box: false` (Recharts'
  `allowEscapeViewBox`, inverted default) to keep the tooltip inside the chart box as before. The theme's
  `.dx-chart-tooltip` rules split by placement; a stylesheet of your own that positions the tooltip should select
  `:not([popover])` for the in-box one.
- **Sheet, Drawer and the modal Popover reverse their entry when closed in the middle of it.** Each enters and exits with
  one transition (`translate` for the two edge panels, `opacity`, `scale` and `translate` for the Popover) instead of a
  keyframe pair, so a close while the panel is still sliding or fading in carries it back from where it is, where it used
  to jump to the open pose and leave from there. Your own `animation` on these panels no longer meets the theme's
  keyframes; set `transition` for a different motion. A non-modal Popover, the other floating panels and a non-`<dialog>`
  edge panel keep their keyframes.
- **Popovers, menus, tooltips, hover cards, select and combobox lists open through one page executor.** The open level
  is decided in Rust and applied by the bridge's executor, which never reports its own show or hide back and stamps a
  light dismiss or Escape with the command it answers, so a late browser event can no longer reopen a menu that was just
  closed or close one that was just reopened, on a slow channel such as a desktop webview.
- **Input OTP's character filter is one decision in Rust.** The pattern (`OtpPattern`) and the length bound are decided
  by the library's `otp-filter` behaviour for a keystroke, a paste, a replacement text, an autofill and a committed
  composition on web and desktop alike, instead of a script written into the page. An input method's composition is left
  alone until it ends and its committed text is then filtered; the behaviour is the first to write a control's value (the
  `value` slot) and re-dispatches the `input` event for the text it wrote.
- **A padded pie with no `inner_radius` gets a small hole sized by its padding.** The slices' inner edges sit on one circle
  instead of ending in tips at the centre; an explicit `inner_radius` is used as given, and `padding_angle: 0` draws as before.
- **Dialog, AlertDialog and CommandDialog panels centre with `translate` and zoom with `scale`.** The panel's
  `transform` is now unset (it was `translate(-50%, -50%)`), so a stylesheet of yours that sets `transform` on
  `.dx-dialog`, `.dx-alert-dialog` or `.dx-command-dialog` now composes with the centring instead of replacing it; move
  such an offset to `translate` or `scale` only if you meant to replace the centring.
- **State attributes are presence attributes; `data-state` is gone.** Every component states its state with a Base UI
  presence attribute (`data-open` / `data-closed`, `data-checked` / `data-unchecked` / `data-indeterminate`, `data-active`,
  `data-hidden`, `data-selected`, `data-pressed`, `data-loading`, ...): present (and empty) while the state holds, absent otherwise.
  Booleans are never written as `data-x="true"` or `data-x="false"` any more, so `[data-disabled]` matches exactly when the
  component is disabled. If your own CSS or tests select `data-state="open"`, `[data-disabled="true"]` and the like, move them with the
  old-to-new table in [`dev-docs/state-attributes.md`](./dev-docs/state-attributes.md). The chart primitives keep Recharts'
  `data-active` and `data-state` on bars, arcs and the tooltip.
- **Hover-opened menus close as fast as Base UI's.** NavigationMenu, Navbar and a hover-opened submenu
  (DropdownMenu, ContextMenu) now close 50 ms (0 ms for a submenu) after the pointer leaves, down from 300 ms / 200 ms.
  A pointer moving from the trigger toward the open panel is tracked against the panel's measured position and keeps
  it open while it stays inside that path ("a safe triangle"), so a diagonal move to the panel still reaches it
  before the shorter delay would close it.
- **A drag released toward a slide selects it at the release.** The dots, the arrows' disabled state and `on_value_change`
  now follow the destination of a mouse or pen drag release as soon as it is known, instead of after the release scroll
  has ended. Arrow clicks, keys, dot picks, `scroll_to` and autoplay already did so; each fires once, at the intent, and the
  settle at the end of the scroll confirms the same slide without a second callback. A free wheel or touch scroll still
  selects once it has come to rest, and `drag_free` has no destination to announce.

### Fixed

- A Lightbox opened at any item shows that item on its first frame and flies it in from its own thumbnail; the carousel
  no longer slides there from the first item. A windowed `CarouselVirtualContent` starts its window at the slide asked
  for, and that slide is the scroller's initial scroll target (`scroll-initial-target` in Chromium; another engine aligns
  it one frame later, behind the flight's hold).
- A paste into Input OTP keeps every accepted character of the code (one with separators, one longer than the field, one
  over a selected slot) and no longer depends on the browser's `maxlength` trim; the paste is decided by the same Rust
  rule as a keystroke.
- A closed Combobox with groups no longer leaves its group headings in the page: `ComboboxGroupLabel` renders only
  while the list renders, like the group and the options around it.
- A pie's `padding_angle` leaves a gap of the same width along its whole length. A full pie's slices used to meet in a
  point at the centre, so the gap closed to nothing toward the middle; the facing edges are now parallel and each slice
  ends in a tip short of the centre. A slice thinner than the gap is not drawn. The option, its unit and a donut's gap are
  unchanged.
- Calendar: an unavailable or disabled day that is today keeps the muted ink and the line-through; only today's fill
  marks it as today. Today's foreground ink applied over the unavailable ink before, so on the days the date picker
  demo's unavailable ranges covered today, that day read as pickable.
- The chart tooltip fades in as well as out in every browser. A closed tooltip is now transparent and `visibility: hidden`
  instead of `display: none` with an `@starting-style` entry, so the entry no longer depends on the engine animating from
  `display: none`; it starts when the tooltip is placed, and reduced motion shows neither fade.
- Dialog, AlertDialog and CommandDialog, and the scrim behind every modal dialog, fade in on engines that do not animate a
  transition out of `display: none`: the `<dialog>` is rendered a frame before it gets `data-open`, so the entry is the same
  `transition` as the exit, with no `@starting-style`, and a close in the middle of the entry reverses it. That first
  frame is `data-entering`, not `data-closed`: it takes pointer events (a press on it is not lost), and `data-closed`
  alone carries `pointer-events: none` (a consumer stylesheet that keyed pointer events on the dialog's base rule
  moves them to `[data-closed]`). The dialog
  panel now centres with `translate: -50% -50%` and zooms with `scale`, not one `transform`; a style that overrode the
  panel's `transform` moves to those properties. The theme's check refuses a new `@starting-style` rule.
- A menu root (DropdownMenu, ContextMenu, Menubar) given an `id` that changes later keeps its outside-press and
  outside-focus dismissal: the dismiss layer follows the current `id` instead of the first one, and returns to the
  generated id when the `id` is dropped.
- On desktop with two windows, a Slider, Resizable handle or ColorPicker drag in the second window now tracks the
  pointer while the first window has a drag in progress, and a form reset in one window no longer queues behind the
  other window's read: the pointer bridge and the reset read are per window. The scroll lock and the
  once-per-page stylesheets (scrollbar gutter, anchored positioning, top-layer ink, toast base) are per window too,
  so a second window's dialog locks its own page and gets its own styles.
- Pressing Escape just after a submenu starts closing (during its close animation) no longer swallows the key: the
  enclosing menu now receives it and closes too, instead of being left open.
- A non-primary pointer button (middle-click, a stylus's barrel button) on a Slider, Resizable handle or
  ColorPicker's draggable area is no longer intercepted; only a primary press starts the drag, so the browser's own
  handling of other buttons (e.g. middle-click autoscroll) reaches the element again.
- Escape no longer closes an open Dialog, Menu or Popover while an IME composition (e.g. typing Japanese or Chinese)
  is in progress; it now only cancels the composition, as the input method expects.
