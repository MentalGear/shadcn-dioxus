use crate::components::carousel::{
    Carousel, CarouselNext, CarouselPrevious, CarouselVirtualContent,
};
use crate::components::dialog::{Dialog, DialogTitle, Flight, FlightTarget};
use crate::components::icons::{ChevronLeft, ChevronRight};
use dioxus::prelude::*;
use dioxus_primitives::dioxus_attributes::attributes;
use dioxus_primitives::modality::FocusTarget;
use dioxus_primitives::{merge_attributes, use_controlled};

/// What the parts of one [`Lightbox`] share: the items and their callbacks, typed by the item type
/// `T`. [`LightboxCounter`] and [`LightboxCaption`] read it through `use_context`, so a part of
/// another item type finds no context instead of downcasting a type-erased value.
#[derive(Clone, Copy)]
pub struct LightboxContext<T: Clone + PartialEq + 'static> {
    items: ReadSignal<Vec<T>>,
    render_item: Callback<(usize, T), Element>,
    caption: Option<Callback<(usize, T), Option<String>>>,
    flight: Option<Flight>,
    current: Memo<usize>,
}

impl<T: Clone + PartialEq + 'static> LightboxContext<T> {
    /// The item at `index`, `None` past the end.
    pub fn item(&self, index: usize) -> Option<T> {
        self.items.read().get(index).cloned()
    }

    /// The number of items.
    pub fn len(&self) -> usize {
        self.items.read().len()
    }

    /// Whether the list is empty.
    #[allow(dead_code, reason = "a registry component: an app that installs it uses a different subset than the preview's demos")]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The index of the slide shown.
    pub fn current(&self) -> usize {
        (self.current)()
    }
}

/// The props for the [`Lightbox`] component.
#[derive(Props, Clone, PartialEq)]
pub struct LightboxProps<T: Clone + PartialEq + 'static> {
    /// The items, in order. Any item type; the slides are mounted through a windowed carousel, so a
    /// list of tens of thousands keeps about twenty slides in the page.
    pub items: ReadSignal<Vec<T>>,

    /// Renders one slide from its index and item. The content is not limited to images.
    pub render_item: Callback<(usize, T), Element>,

    /// The caption under a slide: its text for an index and item, `None` for no caption.
    #[props(default)]
    pub caption: Option<Callback<(usize, T), Option<String>>>,

    /// The controlled open state.
    pub open: ReadSignal<Option<bool>>,

    /// The initial open state when uncontrolled.
    #[props(default)]
    pub default_open: bool,

    /// Called when the lightbox opens or closes (the close button, Escape, a backdrop press).
    #[props(default)]
    pub on_open_change: Callback<bool>,

    /// The controlled index of the slide shown.
    pub index: ReadSignal<Option<usize>>,

    /// The initial index when uncontrolled.
    #[props(default)]
    pub default_index: usize,

    /// Called whenever the slide shown changes.
    #[props(default)]
    pub on_index_change: Callback<usize>,

    /// The fly-in: a [`use_flight`](crate::components::dialog::use_flight) handle whose `source(index)` is
    /// spread on each item's thumbnail. The thumbnail of the item opened flies into its slide once the
    /// carousel is in place, and the slide shown flies back into its own thumbnail at the close. An item
    /// with no thumbnail on screen opens and closes with the plain fade.
    #[props(default)]
    pub flight: Option<Flight>,

    /// The accessible name of the lightbox. Defaults to `"Gallery"`.
    #[props(into, default = "Gallery".to_string())]
    pub label: String,

    /// Additional attributes for the dialog panel.
    #[props(extends = GlobalAttributes)]
    pub attributes: Vec<Attribute>,
}

/// A modal that shows one item of a list at a time: previous and next buttons, arrow keys, the
/// carousel's swipe and drag, a counter and an optional caption. Close with the corner button,
/// Escape or a press on the backdrop.
#[component]
pub fn Lightbox<T: Clone + PartialEq + 'static>(props: LightboxProps<T>) -> Element {
    let (current, set_current) =
        use_controlled(props.index, props.default_index, props.on_index_change);
    let index_prop = use_memo(move || Some(current()));
    use_context_provider(|| LightboxContext::<T> {
        items: props.items,
        render_item: props.render_item,
        caption: props.caption,
        flight: props.flight,
        current,
    });
    // The carousel root takes the keys, so a keyboard open lands where the arrows page.
    let initial_focus = use_callback(|_| {
        FocusTarget::selector("[data-dx-lightbox-carousel] .dx-carousel-content")
    });

    // The panel is wide: the slide is the content.
    let base = attributes!(div {
        class: "dx-lightbox",
        "data-slot": "lightbox",
        "data-dx-root": "",
        style: "max-width: min(64rem, calc(100% - 2rem));",
    });
    let merged = merge_attributes(vec![base, props.attributes]);
    let label = props.label.clone();

    rsx! {
        document::Link { rel: "stylesheet", href: asset!("/src/components/lightbox/style.css") }
        Dialog {
            open: props.open,
            default_open: props.default_open,
            on_open_change: props.on_open_change,
            flight: props.flight.map(|flight| flight.at(current())),
            initial_focus: Some(initial_focus),
            attributes: merged,
            DialogTitle { "data-dx-visually-hidden": "", "{label}" }
            Carousel {
                value: ReadSignal::from(index_prop),
                on_value_change: move |i: usize| set_current.call(i),
                aria_label: "{props.label} slides",
                "data-dx-lightbox-carousel": "",
                CarouselPrevious { ChevronLeft {} }
                CarouselNext { ChevronRight {} }
                CarouselVirtualContent::<T> {
                    items: props.items,
                    render_item: move |(i, item): (usize, T)| rsx! {
                        LightboxSlide::<T> { index: i, item }
                    },
                }
            }
            div { class: "dx-lightbox-footer",
                LightboxCaption::<T> {}
                LightboxCounter::<T> {}
            }
        }
    }
}

/// The wrapper of a slide's item: it hugs the item, so the fly-in lands on the item's own box.
const SLIDE_ITEM_STYLE: &str =
    "display: flex; max-width: 100%; max-height: 100%; align-items: center; justify-content: center;";

/// One slide: the item, inside the flight's target of its index when the lightbox has a fly-in.
#[component]
fn LightboxSlide<T: Clone + PartialEq + 'static>(
    /// The slide's index in the list.
    index: usize,
    /// The slide's item.
    item: T,
) -> Element {
    let ctx: LightboxContext<T> = use_context();
    let positioned = use_carousel_positioned_placeholder();
    let content = ctx.render_item.call((index, item));
    rsx! {
        div { class: "dx-lightbox-slide",
            if let Some(flight) = ctx.flight {
                FlightTarget { flight, item: index, ready: positioned, style: SLIDE_ITEM_STYLE, {content} }
            } else {
                div { style: SLIDE_ITEM_STYLE, {content} }
            }
        }
    }
}

/// Whether the carousel stands at the slide shown, the fly-in's `ready`; called inside the carousel. PLACEHOLDER:
/// always `true`, so the flight lands as soon as the slide is mounted. Row 545's
/// `dioxus_primitives::carousel::use_carousel_positioned` replaces it.
fn use_carousel_positioned_placeholder() -> ReadSignal<bool> {
    use_hook(|| ReadSignal::new(Signal::new(true)))
}

/// The counter, `"3 / 90 000"`, inside a [`Lightbox`] of item type `T`.
#[component]
pub fn LightboxCounter<T: Clone + PartialEq + 'static>() -> Element {
    let ctx: LightboxContext<T> = use_context();
    let text = counter_text(ctx.current(), ctx.len());
    rsx! {
        p {
            class: "dx-lightbox-counter",
            "data-slot": "lightbox-counter",
            aria_live: "polite",
            "{text}"
        }
    }
}

/// The caption of the slide shown inside a [`Lightbox`] of item type `T`; nothing when the
/// caption callback returns `None`.
#[component]
pub fn LightboxCaption<T: Clone + PartialEq + 'static>() -> Element {
    let ctx: LightboxContext<T> = use_context();
    let current = ctx.current();
    let text = ctx
        .caption
        .zip(ctx.item(current))
        .and_then(|(caption, item)| caption.call((current, item)));
    rsx! {
        if let Some(text) = text {
            p { class: "dx-lightbox-caption", "data-slot": "lightbox-caption", "{text}" }
        }
    }
}

/// `"3 / 90 000"`: the one-based position and the count, thousands grouped by a narrow no-break space.
fn counter_text(index: usize, len: usize) -> String {
    format!("{} / {}", group(index + 1), group(len))
}

fn group(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_counter_groups_thousands() {
        assert_eq!(counter_text(2, 90_000), "3 / 90\u{202f}000");
        assert_eq!(counter_text(0, 5), "1 / 5");
    }

    /// A trait that `LightboxContext<T>` implements for its own `T` only: the parts of a lightbox
    /// are typed by `T`, so a context of one item type is not a context of another.
    trait ContextOf<T> {}
    impl<T: Clone + PartialEq + 'static> ContextOf<T> for LightboxContext<T> {}

    /// The ambiguity trick (as `static_assertions::assert_not_impl_any`): `some_item` resolves only
    /// while the type has no impl of the bound named by `Invalid`; with one it is ambiguous and the
    /// test does not compile.
    trait AmbiguousIfImpl<A> {
        fn some_item() {}
    }
    impl<T: ?Sized> AmbiguousIfImpl<()> for T {}
    struct Invalid;
    impl<T: ?Sized + ContextOf<String>> AmbiguousIfImpl<Invalid> for T {}

    /// Compiles only while `C` is a context of `T`.
    fn part_accepts<T, C: ContextOf<T>>() {}

    #[test]
    fn a_context_is_a_context_of_its_own_item_type() {
        part_accepts::<u32, LightboxContext<u32>>();
    }

    #[test]
    fn a_context_of_one_item_type_is_not_a_context_of_another() {
        // Does not compile if `LightboxContext<u32>` is a `ContextOf<String>`.
        <LightboxContext<u32> as AmbiguousIfImpl<_>>::some_item();
    }
}
