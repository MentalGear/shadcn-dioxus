use crate::components::button::{Button, ButtonVariant};

use super::super::component::{
    use_lightbox_source, Dialog, DialogDescription, DialogHeader, DialogMedia, DialogTitle,
};
use dioxus::prelude::*;
use dioxus_primitives::dioxus_attributes::attributes;
use dioxus_primitives::merge_attributes;

/// The photo: one generated SVG, the same image in the thumbnail and in the dialog, so nothing is fetched.
const PHOTO: &str = "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 400 300'><defs><linearGradient id='g' x1='0' y1='0' x2='1' y2='1'><stop offset='0' stop-color='%23f97316'/><stop offset='1' stop-color='%236366f1'/></linearGradient></defs><rect width='400' height='300' fill='url(%23g)'/><circle cx='290' cy='90' r='42' fill='white' fill-opacity='0.85'/><path d='M0 300 L130 150 L220 240 L290 180 L400 300 Z' fill='black' fill-opacity='0.35'/></svg>";

/// A lightbox: the clicked thumbnail appears to grow into the dialog's media and shrinks back on close
/// (`DialogMedia` with the thumbnail's `use_lightbox_source` handle). "Remove thumbnail" takes the source out of the page
/// while the dialog is open: the close is then the plain fade-and-scale. The media's source is the target of the close:
/// the second thumbnail's source becomes the media's while the dialog is open ("Close into the second thumbnail"), and a
/// dialog opened without a source ("Open without a thumbnail") still closes into it.
#[component]
pub fn Demo() -> Element {
    let mut open = use_signal(|| false);
    let mut thumbnail = use_signal(|| true);
    let source = use_lightbox_source();
    let second = use_lightbox_source();
    // The source the media flies to: the thumbnail that opened it, the second one, or none.
    let mut target = use_signal(|| Some(0usize));
    let media_source = match target() {
        Some(0) => Some(source),
        Some(_) => Some(second),
        None => None,
    };

    let thumbnail_attributes = merge_attributes(vec![
        attributes!(img {
            src: PHOTO,
            alt: "A sunset over mountains",
            width: "128",
            height: "96",
            style: "display: block; border-radius: var(--dx-radius-md);",
        }),
        source.attributes(),
    ]);

    let second_attributes = merge_attributes(vec![
        attributes!(img {
            src: PHOTO,
            alt: "The same sunset, second thumbnail",
            width: "64",
            height: "48",
            style: "display: block; border-radius: var(--dx-radius-md);",
        }),
        second.attributes(),
    ]);

    rsx! {
        if thumbnail() {
            button {
                r#type: "button",
                aria_label: "Open photo",
                style: "display: inline-block; padding: 0; border: 0; border-radius: var(--dx-radius-md); background: none; cursor: zoom-in;",
                onclick: move |_| {
                    target.set(Some(0));
                    open.set(true);
                },
                img { ..thumbnail_attributes }
            }
            button {
                r#type: "button",
                aria_label: "Open photo from the second thumbnail",
                style: "display: inline-block; margin-inline-start: var(--dx-space-3); padding: 0; border: 0; border-radius: var(--dx-radius-md); background: none; cursor: zoom-in;",
                onclick: move |_| {
                    target.set(Some(1));
                    open.set(true);
                },
                img { ..second_attributes }
            }
            Button {
                r#type: "button",
                variant: ButtonVariant::Outline,
                style: "margin-inline-start: var(--dx-space-3);",
                onclick: move |_| {
                    target.set(None);
                    open.set(true);
                },
                "Open without a thumbnail"
            }
        } else {
            Button {
                r#type: "button",
                variant: ButtonVariant::Outline,
                onclick: move |_| thumbnail.set(true),
                "Restore thumbnail"
            }
        }
        Dialog {
            open: open(),
            on_open_change: move |v| open.set(v),
            style: "max-width: min(32rem, calc(100% - 2rem));",
            DialogMedia {
                source: media_source,
                style: "line-height: 0;",
                img {
                    src: PHOTO,
                    alt: "A sunset over mountains, large",
                    style: "display: block; width: 100%; height: auto; border-radius: var(--dx-radius-md);",
                }
            }
            DialogHeader {
                DialogTitle { "Sunset over the mountains" }
                DialogDescription { "The thumbnail you clicked grows into this photo." }
            }
            Button {
                r#type: "button",
                variant: ButtonVariant::Outline,
                onclick: move |_| thumbnail.set(false),
                "Remove thumbnail"
            }
            Button {
                r#type: "button",
                variant: ButtonVariant::Outline,
                "data-lightbox-demo": "to-second",
                onclick: move |_| target.set(Some(1)),
                "Close into the second thumbnail"
            }
        }
    }
}
