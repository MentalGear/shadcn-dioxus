A modal that shows one item of a list at a time. It is a `Dialog` around a `Carousel`: previous and next buttons, the arrow keys, a swipe on touch and a drag with a mouse or pen page through the items, a counter reads `3 / 90 000`, and an optional caption sits under the slide. The items come in as a list plus a render callback, so a slide can be an image, a card or anything else.

## Component Structure

```rust
let items = use_signal(|| vec!["Dawn".to_string(), "Harbour".to_string(), "Ridge".to_string()]);
let mut open = use_signal(|| false);
let mut index = use_signal(|| 0usize);

// `T` is the item type: the list, the render callback and the caption all take it.
Lightbox::<String> {
    items,
    // One slide, from its index and item. Return an image, a card, anything.
    render_item: |(_, name): (usize, String)| rsx! { p { "{name}" } },
    // Optional: the text under the slide, `None` for none.
    caption: |(i, name): (usize, String)| Some(format!("{}: {name}", i + 1)),
    // There is no trigger part: open it from your own handler.
    open: open(),
    on_open_change: move |value| open.set(value),
    // The index is yours, so a page can follow the slide shown.
    index: index(),
    on_index_change: move |i| index.set(i),
}
```

## Closing

The corner button, Escape and a press on the backdrop close it, through `on_open_change`. A keyboard open focuses the carousel, so the arrow keys page right away and Escape still closes.

## Many items

The slides are mounted through a windowed carousel, so a list of tens of thousands keeps about twenty-one slides in the page, and the lightbox opens on any index without mounting the others.

## Fly-in

Pass `flight` and the thumbnail of the item pressed flies into its slide, and the slide shown flies back into its own thumbnail when the lightbox closes. Create the handle with `use_flight()` (from the dialog component) and spread `flight.source(index)` on each thumbnail.

The flight is the browser's View Transition: the thumbnail and the slide share one `view-transition-name` (`dx-flight`) for the flight only, and the browser flies and cross-fades their own pixels above the dialog. The page behind stays on screen until the carousel stands at the slide (at most 300 ms), so the lightbox never shows another slide first. A close during the fly-in plays the flight back. While a flight runs (about 300 ms) the page takes no pointer input.

A browser without View Transitions, `prefers-reduced-motion: reduce`, and an item with no thumbnail on screen (scrolled out of a virtual list) give the plain fade. Restyle the flight with `::view-transition-group(dx-flight)`, `::view-transition-image-pair(dx-flight)`, `::view-transition-old(dx-flight)` and `::view-transition-new(dx-flight)`.

## Not in this version

Zoom, a thumbnail strip, video, deep links and swipe-to-dismiss.
