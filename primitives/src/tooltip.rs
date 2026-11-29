//! Defines the [`Tooltip`] component and its sub-components, which provide contextual information when hovering or focusing on elements.

use crate::hover_surface::{HoverSurface, HoverSurfaceContent, HoverSurfaceTrigger, TOOLTIP};
use crate::{AsChild, ContentAlign, ContentSide};
use dioxus::prelude::*;

/// Default [`TooltipProps::delay`], in milliseconds: how long the pointer must
/// rest on the trigger before the tooltip opens. Base UI's `Tooltip.Trigger`
/// `delay` default (`OPEN_DELAY = 600`,
/// `packages/react/src/tooltip/utils/constants.ts`).
pub const DEFAULT_TOOLTIP_DELAY: u64 = 600;

/// Default [`TooltipProps::close_delay`], in milliseconds: Base UI's
/// `Tooltip.Trigger` `closeDelay` default (`closeDelay ?? 0`) -- a tooltip
/// closes the instant the pointer leaves.
pub const DEFAULT_TOOLTIP_CLOSE_DELAY: u64 = 0;

/// The props for the [`Tooltip`] component
#[derive(Props, Clone, PartialEq)]
pub struct TooltipProps {
    /// Whether the tooltip is open
    pub open: ReadSignal<Option<bool>>,

    /// Default open state when uncontrolled
    #[props(default)]
    pub default_open: bool,

    /// Callback when open state changes
    #[props(default)]
    pub on_open_change: Callback<bool>,

    /// Whether the tooltip is disabled
    #[props(default)]
    pub disabled: ReadSignal<bool>,

    /// Milliseconds the pointer must rest on the trigger before the tooltip
    /// opens (Radix `Tooltip` `delayDuration`, Base UI `Tooltip.Trigger`
    /// `delay`). Defaults to 600, Base UI's value; `0` opens on contact.
    /// Keyboard focus opens it at once.
    #[props(default = ReadSignal::new(Signal::new(DEFAULT_TOOLTIP_DELAY)))]
    pub delay: ReadSignal<u64>,

    /// Milliseconds the tooltip stays open after the pointer leaves the
    /// trigger (Base UI `Tooltip.Trigger` `closeDelay`). Defaults to 0. While
    /// it is above 0 the pointer can move onto the tooltip itself, which
    /// cancels the close. Blur and Escape close it at once.
    #[props(default = ReadSignal::new(Signal::new(DEFAULT_TOOLTIP_CLOSE_DELAY)))]
    pub close_delay: ReadSignal<u64>,

    /// Additional attributes for the tooltip
    #[props(extends = GlobalAttributes)]
    pub attributes: Vec<Attribute>,

    /// The children of the tooltip component, which should include a [`TooltipTrigger`] and a [`TooltipContent`].
    pub children: Element,
}

/// # Tooltip
///
/// The `Tooltip` component provides contextual information when users hover or focus on an
/// element. It consists of a [`TooltipTrigger`] that activates the tooltip and a [`TooltipContent`]
/// that displays the message.
///
/// ## No `open_on_hover` option
///
/// Unlike the menus' `open_on_hover` switch (`NavigationMenu`, `Navbar`,
/// `Menubar`, the `DropdownMenu`/`ContextMenu` submenus), a tooltip has no
/// click-activated mode: hover and keyboard focus *are* its definition (WAI-ARIA
/// tooltip: a non-interactive hint shown on hover/focus, never the only way
/// to reach information). For a panel opened by a click, use
/// [`crate::popover`].
///
/// ## Delays
///
/// [`TooltipProps::delay`] and [`TooltipProps::close_delay`] (milliseconds)
/// are Radix `Tooltip`'s `delayDuration` and Base UI `Tooltip.Trigger`'s
/// `delay`/`closeDelay`, with Base UI's defaults: 600 to open, 0 to close.
///
/// - Nothing opens until the pointer has rested on the trigger for `delay`
///   (`0` opens on contact, as shadcn's `TooltipProvider delay={0}` does);
///   leaving before then cancels the open, so sweeping across a toolbar flashes
///   nothing.
/// - With `close_delay` above 0 the tooltip outlives the pointer leaving the
///   trigger by that long, and entering the tooltip (or the trigger again)
///   cancels the close.
/// - Keyboard focus opens the tooltip at once and blur or Escape close it at
///   once: the delays are a pointer's, not a keyboard's.
/// - The timers belong to the component's scope, so unmounting cancels them,
///   and `disabled` is re-checked when one fires.
/// - There is no provider-wide "skip the delay for the next tooltip" group
///   (Radix `skipDelayDuration`, Base UI `Tooltip.Provider`); set `delay` per
///   tooltip instead.
///
/// ## Example
///
/// ```rust
/// use dioxus::prelude::*;
/// use dioxus_primitives::{tooltip::{Tooltip, TooltipContent, TooltipTrigger}, ContentSide};
///
/// #[component]
/// fn Demo() -> Element {
///     rsx! {
///         Tooltip {
///             TooltipTrigger {
///                 "Rich content"
///             }
///             TooltipContent {
///                 side: ContentSide::Left,
///                 style: "width: 200px;",
///                 h4 { style: "margin-top: 0; margin-bottom: 8px;", "Tooltip title" }
///                 p { style: "margin: 0;", "This tooltip contains rich HTML content with styling." }
///             }
///         }
///     }
/// }
/// ```
///
/// ## Styling
///
/// The [`Tooltip`] component defines the following data attributes you can use to control styling:
/// - `data-open` / `data-closed`: Exactly one is present: whether this part is open.
/// - `data-open` / `data-closed`: Present (empty) while open / closed, absent otherwise.
/// - `data-disabled`: Indicates if the tooltip is disabled. Values are `true` or `false`.
#[component]
pub fn Tooltip(props: TooltipProps) -> Element {
    rsx! {
        HoverSurface {
            config: TOOLTIP,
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

/// The props for the [`TooltipTrigger`] component
#[derive(Props, Clone, PartialEq)]
pub struct TooltipTriggerProps {
    /// Optional ID for the trigger element
    #[props(default)]
    pub id: Option<String>,

    /// Render the trigger element as a custom component/element.
    /// The callback gets the merged attributes (listeners included) and the children, see
    /// [`AsChild`].
    #[props(default)]
    pub r#as: Option<Callback<AsChild, Element>>,

    /// Additional attributes for the trigger element
    #[props(extends = GlobalAttributes)]
    pub attributes: Vec<Attribute>,

    /// The children of the trigger element
    pub children: Element,
}

/// # TooltipTrigger
///
/// The trigger element for the [`Tooltip`] component. When users hover over or focus on this element, the tooltip content will be displayed.
///
/// This must be used inside a [`Tooltip`] component.
///
/// ## Example
///
/// ```rust
/// use dioxus::prelude::*;
/// use dioxus_primitives::{tooltip::{Tooltip, TooltipContent, TooltipTrigger}, ContentSide};
///
/// #[component]
/// fn Demo() -> Element {
///     rsx! {
///         Tooltip {
///             TooltipTrigger {
///                 "Rich content"
///             }
///             TooltipContent {
///                 side: ContentSide::Left,
///                 style: "width: 200px;",
///                 h4 { style: "margin-top: 0; margin-bottom: 8px;", "Tooltip title" }
///                 p { style: "margin: 0;", "This tooltip contains rich HTML content with styling." }
///             }
///         }
///     }
/// }
/// ```
#[component]
pub fn TooltipTrigger(props: TooltipTriggerProps) -> Element {
    rsx! {
        HoverSurfaceTrigger {
            id: props.id,
            r#as: props.r#as,
            attributes: props.attributes,
            {props.children}
        }
    }
}

/// The props for the [`TooltipContent`] component
#[derive(Props, Clone, PartialEq)]
pub struct TooltipContentProps {
    /// Optional ID for the tooltip content
    #[props(default)]
    pub id: ReadSignal<Option<String>>,

    /// Side of the trigger to place the tooltip
    #[props(default = ContentSide::Top)]
    pub side: ContentSide,

    /// Alignment of the tooltip relative to the trigger
    #[props(default = ContentAlign::Center)]
    pub align: ContentAlign,

    /// Additional attributes for the tooltip content element
    #[props(extends = GlobalAttributes)]
    pub attributes: Vec<Attribute>,

    /// The children of the tooltip content
    pub children: Element,
}

/// # TooltipContent
///
/// The content component for the [`Tooltip`] that displays the actual tooltip message. The content will only be
/// rendered when the tooltip is open (as controlled by the [`TooltipTrigger`] component).
///
/// This must be used inside a [`Tooltip`] component.
///
/// ## Example
///
/// ```rust
/// use dioxus::prelude::*;
/// use dioxus_primitives::{tooltip::{Tooltip, TooltipContent, TooltipTrigger}, ContentSide};
///
/// #[component]
/// fn Demo() -> Element {
///     rsx! {
///         Tooltip {
///             TooltipTrigger {
///                 "Rich content"
///             }
///             TooltipContent {
///                 side: ContentSide::Left,
///                 style: "width: 200px;",
///                 h4 { style: "margin-top: 0; margin-bottom: 8px;", "Tooltip title" }
///                 p { style: "margin: 0;", "This tooltip contains rich HTML content with styling." }
///             }
///         }
///     }
/// }
/// ```
///
/// ## Styling
///
/// The [`TooltipContent`] component defines the following data attributes you can use to control styling:
/// - `data-open` / `data-closed`: Exactly one is present: whether this part is open.
/// - `data-open` / `data-closed`: Present (empty) while open / closed, absent otherwise.
/// - `data-side`: Indicates which side of the trigger the tooltip is positioned. Values are `top`, `right`, `bottom`, or `left`.
/// - `data-align`: Indicates the alignment of the tooltip. Values are `start`, `center`, or `end`.
#[component]
pub fn TooltipContent(props: TooltipContentProps) -> Element {
    rsx! {
        HoverSurfaceContent {
            id: props.id,
            side: props.side,
            align: props.align,
            attributes: props.attributes,
            {props.children}
        }
    }
}

// SSR test for the duplicate-`style` hazard: a
// `TooltipContentRendered` that set `style: position_anchor_style(&id)` as
// a bare literal alongside `..attributes` would render a caller-supplied `style` (as
// `TooltipContent`'s own doc example demonstrates, and as the `top_layer`
// preview fixture's anchored components do) as a *second*, later
// `style="..."` on the SSR'd element -- `dev-docs/conformance-harness.md`
// hydration-parity Rule 4 (`dioxus-ssr`'s renderer keeps only the first
// `style` it accumulates per element; the WASM client's `set_attribute`
// keeps the last, so SSR and CSR silently disagree about which one wins,
// and the anchor binding this whole module exists to set up is lost on the
// client). Reverting `top_layer::anchored_content_attributes`'s use below
// reproduces this: the SSR'd
// HTML gets two `style="..."` attributes on the content element instead of
// one folded string, and the assertion below goes red.
#[cfg(all(test, not(feature = "native")))]
mod anchor_style_hydration_parity {
    use super::*;
    use crate::test_support::find_element;
    use dioxus_core::NoOpMutations;

    #[component]
    fn OpenTooltipWithCallerStyle() -> Element {
        rsx! {
            Tooltip {
                default_open: true,
                TooltipTrigger { "Trigger" }
                TooltipContent {
                    id: "anchor-style-tooltip-content",
                    style: "min-height: 100px;",
                    "content"
                }
            }
        }
    }

    #[test]
    fn ssr_renders_open_anchored_content_with_one_folded_style_attribute() {
        // `rebuild_in_place` alone never runs `use_animated_open`'s
        // `use_effect` (its own doc: "tasks will not be polled"), so
        // `TooltipContentRendered` would never mount and there would be
        // nothing to assert on. `render_immediate` additionally drains the
        // effect queue and re-diffs the now-dirty `TooltipContent` scope
        // synchronously (no async executor needed, since `default_open:
        // true` means the effect's `show_in_dom.set(open)` branch never
        // spawns a task), which is enough to get the open content into the
        // tree for `dioxus_ssr::render` to serialize.
        let mut dom = VirtualDom::new(OpenTooltipWithCallerStyle);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);

        // Backlog row 108: read through an order-independent attribute-map
        // lookup, not by slicing forward from the `id="..."` match's own
        // position to the next `>` -- `TooltipContent`'s attributes go
        // through `merge_attributes` (this module's own `attributes`
        // variable a few lines up), which sorts by name, so an attribute
        // that sorts earlier than `id` (e.g. a `class`/`data-*` attribute)
        // would silently fall outside a forward-only slice.
        let content = find_element(&html, |attrs| {
            attrs.get("id").map(String::as_str) == Some("anchor-style-tooltip-content")
        })
        .expect("no anchor-style-tooltip-content element in html");
        assert_eq!(
            content.tag.matches("style=\"").count(),
            1,
            "expected exactly one style attribute on the content element, got: {}",
            content.tag
        );
        let style = content.attrs.get("style").expect("style attribute");
        assert!(style.contains("position-anchor"));
        assert!(style.contains("min-height"));
    }

    #[component]
    fn TooltipWithCallerTabindex() -> Element {
        rsx! {
            Tooltip {
                TooltipTrigger { id: "tt-trigger".to_string(), tabindex: "-1", "trigger" }
            }
        }
    }

    #[test]
    fn the_callers_tabindex_wins_on_the_trigger() {
        // The tooltip's trigger yields a clash to the caller; the hover card's own attributes win.
        let mut dom = VirtualDom::new(TooltipWithCallerTabindex);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let trigger = find_element(&html, |a| {
            a.get("id").map(String::as_str) == Some("tt-trigger")
        })
        .expect("trigger");
        assert_eq!(
            trigger.attrs.get("tabindex").map(String::as_str),
            Some("-1"),
            "{html}"
        );
    }
}
