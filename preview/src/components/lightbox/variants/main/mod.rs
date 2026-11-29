use super::super::component::*;
use crate::components::dialog::use_lightbox_source;
use dioxus::prelude::*;
use dioxus_primitives::dialog::LightboxSource;
use dioxus_primitives::dioxus_attributes::attributes;
use dioxus_primitives::merge_attributes;
use std::collections::HashMap;

/// One photo: a generated SVG at two sizes, so the thumbnail and the large image are different files in a real app.
#[derive(Clone, PartialEq)]
struct Photo {
    hue: u32,
    caption: String,
}

fn photos() -> Vec<Photo> {
    ["Dawn", "Harbour", "Ridge", "Meadow", "Dunes", "Glacier", "Orchard", "Canyon"]
        .iter()
        .enumerate()
        .map(|(i, name)| Photo { hue: (i as u32 * 47) % 360, caption: format!("{name}, photo {}", i + 1) })
        .collect()
}

/// The photo as a `data:` image `width` px wide (4:3): nothing is fetched.
fn photo_src(photo: &Photo, width: u32) -> String {
    let height = width * 3 / 4;
    let (h, h2) = (photo.hue, (photo.hue + 60) % 360);
    format!(
        "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 400 300' width='{width}' height='{height}'><defs><linearGradient id='g' x1='0' y1='0' x2='0' y2='1'><stop offset='0' stop-color='hsl({h} 75% 70%)'/><stop offset='1' stop-color='hsl({h2} 70% 88%)'/></linearGradient></defs><rect width='400' height='300' fill='url(%23g)'/><circle cx='300' cy='80' r='34' fill='white' fill-opacity='0.85'/><path d='M0 300 L120 150 L210 240 L290 170 L400 300 Z' fill='black' fill-opacity='0.35'/></svg>"
    )
}

/// A thumbnail button: it registers its image as the fly-in source of its index.
#[component]
fn Thumb(
    index: usize,
    photo: Photo,
    sources: Signal<HashMap<usize, LightboxSource>>,
    on_open: Callback<usize>,
) -> Element {
    let source = use_lightbox_source();
    use_effect(move || {
        sources.write().insert(index, source);
    });
    use_drop(move || {
        sources.write().remove(&index);
    });
    let image = merge_attributes(vec![
        attributes!(img {
            src: photo_src(&photo, 160),
            alt: "{photo.caption}",
            width: "160",
            height: "120",
            style: "display: block; border-radius: var(--dx-radius-md);",
        }),
        source.attributes(),
    ]);
    rsx! {
        button {
            r#type: "button",
            aria_label: "Open {photo.caption}",
            "data-lightbox-thumb": "{index}",
            style: "padding: 0; border: 0; border-radius: var(--dx-radius-md); background: none; cursor: zoom-in;",
            onclick: move |_| on_open.call(index),
            img { ..image }
        }
    }
}

/// A gallery: the lightbox opens on the pressed thumbnail, the photo grows out of it and shrinks into the
/// thumbnail of the photo shown when it closes.
#[component]
pub fn Demo() -> Element {
    let items = use_signal(photos);
    let mut open = use_signal(|| false);
    let mut index = use_signal(|| 0usize);
    let sources = use_signal(HashMap::<usize, LightboxSource>::new);
    let fly_in = use_callback(move |i: usize| sources.read().get(&i).copied());

    rsx! {
        div { style: "display: flex; flex-wrap: wrap; gap: var(--dx-space-3);",
            for (i, photo) in items.read().iter().cloned().enumerate() {
                Thumb {
                    key: "{i}",
                    index: i,
                    photo,
                    sources,
                    on_open: move |i| {
                        index.set(i);
                        open.set(true);
                    },
                }
            }
        }
        Lightbox::<Photo> {
            items,
            render_item: move |(_, photo): (usize, Photo)| rsx! {
                img {
                    src: photo_src(&photo, 960),
                    alt: "{photo.caption}",
                    style: "display: block; max-width: 100%; max-height: min(65vh, 36rem); width: auto; height: auto; border-radius: var(--dx-radius-md);",
                }
            },
            caption: move |(_, photo): (usize, Photo)| Some(photo.caption),
            open: open(),
            on_open_change: move |value| open.set(value),
            index: index(),
            on_index_change: move |i| index.set(i),
            fly_in,
            label: "Photos",
        }
    }
}
