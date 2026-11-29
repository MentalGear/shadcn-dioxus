use super::super::component::*;
use crate::components::button::{Button, ButtonVariant};
use dioxus::prelude::*;

const COUNT: usize = 90_000;

/// A lightbox over 90,000 numbered items; the buttons open it at the first, the middle and the last item.
#[component]
pub fn Demo() -> Element {
    let items = use_signal(|| (0..COUNT).collect::<Vec<usize>>());
    let mut open = use_signal(|| false);
    let mut index = use_signal(|| 0usize);
    rsx! {
        div { style: "display: flex; flex-wrap: wrap; gap: var(--dx-space-2);",
            for (label, at) in [("First", 0usize), ("Middle", COUNT / 2), ("Last", COUNT - 1)] {
                Button {
                    r#type: "button",
                    variant: ButtonVariant::Outline,
                    onclick: move |_| {
                        index.set(at);
                        open.set(true);
                    },
                    "{label} of 90,000"
                }
            }
        }
        Lightbox::<usize> {
            items,
            render_item: move |(_, n): (usize, usize)| rsx! {
                div {
                    "data-lightbox-number": "{n + 1}",
                    style: "display: grid; width: min(24rem, 100%); aspect-ratio: 4 / 3; place-items: center; border-radius: var(--dx-radius-md); background: var(--dx-muted); font-size: var(--dx-text-3xl); font-weight: 600;",
                    "{n + 1}"
                }
            },
            open: open(),
            on_open_change: move |value| open.set(value),
            index: index(),
            on_index_change: move |i| index.set(i),
            label: "Numbers",
        }
    }
}
