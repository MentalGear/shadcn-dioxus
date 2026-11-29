use super::super::component::*;
use crate::components::button::{Button, ButtonVariant};
use crate::components::card::{Card, CardContent, CardDescription, CardHeader, CardTitle};
use dioxus::prelude::*;

/// A list item that is not an image.
#[derive(Clone, PartialEq)]
struct Note {
    title: &'static str,
    body: &'static str,
}

const NOTES: [Note; 4] = [
    Note { title: "Install", body: "Add the component with the CLI and import it where the gallery lives." },
    Note { title: "Items", body: "Any item type works: the lightbox renders each one through a callback you write." },
    Note { title: "Paging", body: "Previous and next, the arrow keys and a swipe all move one slide." },
    Note { title: "Closing", body: "The corner button, Escape and a press on the backdrop close the lightbox." },
];

/// A lightbox over a list of cards: the render callback returns a card, the caption comes from the item.
#[component]
pub fn Demo() -> Element {
    let items = use_signal(|| NOTES.to_vec());
    let mut open = use_signal(|| false);
    let mut index = use_signal(|| 0usize);
    rsx! {
        div { style: "display: flex; flex-wrap: wrap; gap: var(--dx-space-2);",
            for (i, note) in NOTES.iter().enumerate() {
                Button {
                    r#type: "button",
                    variant: ButtonVariant::Outline,
                    onclick: move |_| {
                        index.set(i);
                        open.set(true);
                    },
                    "{note.title}"
                }
            }
        }
        Lightbox::<Note> {
            items,
            render_item: move |(_, note): (usize, Note)| rsx! {
                Card { style: "width: min(28rem, 100%);",
                    CardHeader {
                        CardTitle { "{note.title}" }
                        CardDescription { "{note.body}" }
                    }
                    CardContent { "Slide content can be anything: text, a form, a chart." }
                }
            },
            caption: move |(i, note): (usize, Note)| Some(format!("{}: {}", i + 1, note.title)),
            open: open(),
            on_open_change: move |value| open.set(value),
            index: index(),
            on_index_change: move |i| index.set(i),
            label: "Notes",
        }
    }
}
