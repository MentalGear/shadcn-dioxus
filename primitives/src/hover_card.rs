//! Defines the [`HoverCard`] component and its subcomponents.

use crate::hover_surface::{HoverSurface, HoverSurfaceContent, HoverSurfaceTrigger, HOVER_CARD};
use crate::{ContentAlign, ContentSide};
use dioxus::prelude::*;

/// Default [`HoverCardProps::delay`], in milliseconds: how long the pointer
/// must rest on the trigger before the card opens. Base UI's
/// `PreviewCard.Trigger` `delay` default (`OPEN_DELAY = 600`,
/// `packages/react/src/preview-card/utils/constants.ts`).
pub const DEFAULT_HOVER_CARD_DELAY: u64 = 600;

/// Default [`HoverCardProps::close_delay`], in milliseconds: how long the card
/// stays open after the pointer leaves the trigger (or the card), so it can
/// travel across the gap. Base UI's `PreviewCard.Trigger` `closeDelay` default
/// (`CLOSE_DELAY = 300`, same file).
pub const DEFAULT_HOVER_CARD_CLOSE_DELAY: u64 = 300;

/// The props for the [`HoverCard`] component
#[derive(Props, Clone, PartialEq)]
pub struct HoverCardProps {
    /// Whether the hover card is open
    pub open: ReadSignal<Option<bool>>,

    /// Default open state
    #[props(default)]
    pub default_open: bool,

    /// Callback when open state changes
    #[props(default)]
    pub on_open_change: Callback<bool>,

    /// Whether the hover card is disabled
    #[props(default)]
    pub disabled: ReadSignal<bool>,

    /// Milliseconds the pointer must rest on the trigger before the card
    /// opens (Radix `openDelay`, Base UI `PreviewCard.Trigger` `delay`).
    /// Defaults to 600, Base UI's value. Keyboard focus opens it at once.
    #[props(default = ReadSignal::new(Signal::new(DEFAULT_HOVER_CARD_DELAY)))]
    pub delay: ReadSignal<u64>,

    /// Milliseconds the card stays open after the pointer leaves the trigger
    /// or the card (Radix `closeDelay`, Base UI `closeDelay`). Entering the
    /// card again within that time cancels the close. Defaults to 300, Base
    /// UI's value. Blur and Escape close it at once.
    #[props(default = ReadSignal::new(Signal::new(DEFAULT_HOVER_CARD_CLOSE_DELAY)))]
    pub close_delay: ReadSignal<u64>,

    /// Additional attributes for the hover card
    #[props(extends = GlobalAttributes)]
    pub attributes: Vec<Attribute>,

    /// The children of the hover card
    pub children: Element,
}

/// # HoverCard
///
/// The `HoverCard` component wraps a [`HoverCardTrigger`] and a [`HoverCardContent`]. It provides a way to show additional information when hovering over an element.
///
/// ## No `open_on_hover` option
///
/// Unlike the menus' `open_on_hover` switch (`NavigationMenu`, `Navbar`,
/// `Menubar`, the `DropdownMenu`/`ContextMenu` submenus), a hover card has no
/// click-activated mode: hover (and focus) *is* its definition -- the content
/// is supplementary and must never be the only way to reach anything. For a
/// panel opened by a click, use [`crate::popover`].
///
/// ## Delays
///
/// [`HoverCardProps::delay`] and [`HoverCardProps::close_delay`] (milliseconds)
/// are Radix `HoverCard`'s `openDelay`/`closeDelay` and Base UI
/// `PreviewCard.Trigger`'s `delay`/`closeDelay`, with Base UI's defaults: 600
/// to open, 300 to close.
///
/// - Nothing opens until the pointer has rested on the trigger for `delay`;
///   leaving before then cancels the open, so sweeping across a row of
///   triggers flashes nothing.
/// - Leaving the trigger (or the card) closes after `close_delay`; entering
///   the card, or the trigger again, in that time cancels the close, so the
///   pointer can cross the gap between them.
/// - Keyboard focus opens the card at once and blur or Escape close it at
///   once: the delays are a pointer's, not a keyboard's.
/// - The timers belong to the component's scope, so unmounting cancels them,
///   and `disabled` is re-checked when one fires.
///
/// ## Example
///
/// ```rust
/// use dioxus::prelude::*;
/// use dioxus_primitives::{
///     ContentAlign, ContentSide,
///     hover_card::{
///         HoverCard, HoverCardContent, HoverCardTrigger,
///     }
/// };
///
/// #[component]
/// fn Demo() -> Element {
///     rsx! {
///         HoverCard {
///             HoverCardTrigger {
///                 i { "Dioxus" }
///             }
///             HoverCardContent {
///                 side: ContentSide::Bottom,
///                 div {
///                     padding: "1rem",
///                     "Dioxus is"
///                     i { " the " }
///                     "Rust framework for building fullstack web, desktop, and mobile apps. Iterate with live hotreloading, add server functions, and deploy in record time."
///                 }
///             }
///         }
///     }
/// }
/// ```
///
/// ## Styling
///
/// The [`HoverCard`] component defines the following data attributes you can use to control styling:
/// - `data-open` / `data-closed`: Exactly one is present: whether this part is open.
/// - `data-open` / `data-closed`: Present (empty) while open / closed, absent otherwise.
/// - `data-disabled`: Indicates whether the item is disabled. Values are `true` or `false`.
#[component]
pub fn HoverCard(props: HoverCardProps) -> Element {
    rsx! {
        HoverSurface {
            config: HOVER_CARD,
            open: props.open,
            default_open: props.default_open,
            on_open_change: props.on_open_change,
            disabled: props.disabled,
            delay: props.delay,
            close_delay: props.close_delay,
            attributes: props.attributes,
            {props.children}
        }
    }
}

/// The props for the [`HoverCardTrigger`] component
#[derive(Props, Clone, PartialEq)]
pub struct HoverCardTriggerProps {
    /// Optional ID for the trigger element
    #[props(default)]
    pub id: ReadSignal<Option<String>>,

    /// Additional attributes for the hover card trigger
    #[props(extends = GlobalAttributes)]
    pub attributes: Vec<Attribute>,

    /// The children of the hover card trigger
    pub children: Element,
}

/// # HoverCardTrigger
///
/// The [`HoverCardTrigger`] component triggers the [`HoverCardContent`] to appear when hovered or focused.
///
/// This component must be used inside a [`HoverCard`] component.
///
/// ## Example
///
/// ```rust
/// use dioxus::prelude::*;
/// use dioxus_primitives::{
///     ContentAlign, ContentSide,
///     hover_card::{
///         HoverCard, HoverCardContent, HoverCardTrigger,
///     }
/// };
/// #[component]
/// fn Demo() -> Element {
///     rsx! {
///         HoverCard {
///             HoverCardTrigger {
///                 i { "Dioxus" }
///             }
///             HoverCardContent {
///                 side: ContentSide::Bottom,
///                 div {
///                     padding: "1rem",
///                     "Dioxus is"
///                     i { " the " }
///                     "Rust framework for building fullstack web, desktop, and mobile apps. Iterate with live hotreloading, add server functions, and deploy in record time."
///                 }
///             }
///         }
///     }
/// }
/// ```
#[component]
pub fn HoverCardTrigger(props: HoverCardTriggerProps) -> Element {
    rsx! {
        HoverSurfaceTrigger {
            id: props.id,
            attributes: props.attributes,
            {props.children}
        }
    }
}

/// The props for the [`HoverCardContent`] component
#[derive(Props, Clone, PartialEq)]
pub struct HoverCardContentProps {
    /// Optional ID for the hover card content
    #[props(default)]
    pub id: ReadSignal<Option<String>>,

    /// Side of the trigger to place the hover card
    #[props(default = ContentSide::Top)]
    pub side: ContentSide,

    /// Alignment of the hover card relative to the trigger
    #[props(default = ContentAlign::Center)]
    pub align: ContentAlign,

    /// Keeps the card in the DOM while it is closed, hidden (`hidden`, `data-closed`), like
    /// Radix's `forceMount`: for an animation library that drives the card itself, or content that
    /// should exist in the markup. By default (`false`) a closed card is not rendered at all; it is
    /// mounted when it opens and removed after its exit animation.
    #[props(default = false)]
    pub force_mount: bool,

    /// Additional attributes for the hover card content
    #[props(extends = GlobalAttributes)]
    pub attributes: Vec<Attribute>,

    /// The children of the hover card content
    pub children: Element,
}

/// # HoverCardContent
///
/// The [`HoverCardContent`] component defines the content of the parent [`HoverCard`]. It is only rendered while the hover card is open (and for its exit animation), unless [`HoverCardContentProps::force_mount`] is set, which keeps it in the DOM, hidden, while it is closed.
///
/// This component must be used inside a [`HoverCard`] component.
///
/// ## Example
///
/// ```rust
/// use dioxus::prelude::*;
/// use dioxus_primitives::{
///     ContentAlign, ContentSide,
///     hover_card::{
///         HoverCard, HoverCardContent, HoverCardTrigger,
///     }
/// };
///
/// #[component]
/// fn Demo() -> Element {
///     rsx! {
///         HoverCard {
///             HoverCardTrigger {
///                 i { "Dioxus" }
///             }
///             HoverCardContent {
///                 side: ContentSide::Bottom,
///                 div {
///                     padding: "1rem",
///                     "Dioxus is"
///                     i { " the " }
///                     "Rust framework for building fullstack web, desktop, and mobile apps. Iterate with live hotreloading, add server functions, and deploy in record time."
///                 }
///             }
///         }
///     }
/// }
/// ```
///
/// ## Styling
///
/// The [`HoverCardContent`] component defines the following data attributes you can use to control styling:
/// - `data-open` / `data-closed`: Exactly one is present: whether this part is open.
/// - `data-open` / `data-closed`: Present (empty) while open / closed, absent otherwise.
/// - `data-side`: Indicates the side of the trigger where the hover card is placed. Values are `top`, `right`, `bottom`, or `left`.
/// - `data-align`: Indicates the alignment of the hover card relative to the trigger. Values are `start`, `center`, or `end`.
#[component]
pub fn HoverCardContent(props: HoverCardContentProps) -> Element {
    rsx! {
        HoverSurfaceContent {
            id: props.id,
            side: props.side,
            align: props.align,
            force_mount: props.force_mount,
            attributes: props.attributes,
            {props.children}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[component]
    fn Card(force_mount: bool) -> Element {
        rsx! {
            HoverCard { open: None::<bool>,
                HoverCardTrigger { "trigger" }
                HoverCardContent { force_mount, "card body" }
            }
        }
    }

    fn render(force_mount: bool) -> String {
        let mut dom = VirtualDom::new_with_props(Card, CardProps { force_mount });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_closed_card_is_not_rendered_unless_it_is_force_mounted() {
        // backlog row 425: `force_mount` keeps the closed card in the DOM, hidden; the default
        // renders nothing while it is closed.
        let html = render(false);
        assert!(!html.contains("card body"), "{html}");

        let html = render(true);
        assert!(html.contains("card body"), "{html}");
        assert!(html.contains("data-closed"), "{html}");
        assert!(html.contains("hidden=true"), "{html}");
    }

    #[component]
    fn CardWithCallerTabindex() -> Element {
        rsx! {
            HoverCard { open: None::<bool>,
                HoverCardTrigger { id: "hc-trigger".to_string(), tabindex: "-1", "trigger" }
            }
        }
    }

    #[test]
    fn the_trigger_keeps_its_own_tabindex_over_the_callers() {
        // The hover card's own attributes win a clash (row 93); the tooltip's trigger yields to the caller.
        let mut dom = VirtualDom::new(CardWithCallerTabindex);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let trigger = crate::test_support::find_element(&html, |a| {
            a.get("id").map(String::as_str) == Some("hc-trigger")
        })
        .expect("trigger");
        assert_eq!(
            trigger.attrs.get("tabindex").map(String::as_str),
            Some("0"),
            "{html}"
        );
    }
}
