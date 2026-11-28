//! The one hover-opened surface behind [`crate::tooltip`] and [`crate::hover_card`]: a root that owns the
//! open state and the pointer timers, a trigger that opens it on hover or focus, and content that
//! `top_layer::use_anchored_panel` places. A [`HoverSurfaceConfig`] says what the two kinds differ in; the
//! components are thin wrappers that pick a config and forward their props.

use crate::hover_timers::{use_hover_dismiss, use_hover_timers, HoverTimers};
use crate::state_attrs;
use crate::{
    merge_attributes, use_animated_open, use_controlled, use_id_or, use_unique_id, AsChild,
    ContentAlign, ContentSide,
};
use dioxus::prelude::*;
use dioxus_attributes::attributes;

/// When the trigger carries `aria-describedby` toward the content.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Describes {
    /// Always (a tooltip: the content is the trigger's accessible description).
    Always,
    /// Only while the content is open (a hover card).
    WhileOpen,
}

/// The `data-dx-anchored` kind of the content, which the engine's anchor stylesheet selects on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurfaceKind {
    Tooltip,
    HoverCard,
}

/// What a hover surface does differently per component.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct HoverSurfaceConfig {
    /// The content's engine kind.
    pub(crate) kind: SurfaceKind,
    /// Pixels between trigger and content.
    pub(crate) gap: u32,
    /// The ARIA relation from trigger to content.
    pub(crate) describes: Describes,
    /// The `role` of the trigger element, if the surface sets one.
    pub(crate) trigger_role: Option<&'static str>,
    /// Whether the trigger renders a generated `id` when the caller gives none.
    pub(crate) trigger_generated_id: bool,
    /// Whether a press on the trigger closes the surface and the focus that press causes does not reopen
    /// it (only keyboard focus opens).
    pub(crate) press_closes: bool,
    /// Whether any page scroll closes the surface.
    pub(crate) close_on_scroll: bool,
    /// Whose attribute wins a clash on the trigger: the caller's (a tooltip) or the surface's own (a hover
    /// card, row 93's "owned wins"). Listeners run both either way.
    pub(crate) caller_wins: bool,
    /// Whether the content mounts in the same render as `open` (the server's too), not a few frames after it: a
    /// surface that is open from the first render (a chart's `default_index`) then has its markup before the
    /// client runs.
    pub(crate) mount_with_open: bool,
}

/// [`crate::tooltip`]'s configuration.
pub(crate) const TOOLTIP: HoverSurfaceConfig = HoverSurfaceConfig {
    kind: SurfaceKind::Tooltip,
    gap: 4,
    describes: Describes::Always,
    trigger_role: None,
    trigger_generated_id: false,
    press_closes: true,
    close_on_scroll: true,
    caller_wins: true,
    mount_with_open: false,
};

/// [`crate::hover_card`]'s configuration.
pub(crate) const HOVER_CARD: HoverSurfaceConfig = HoverSurfaceConfig {
    kind: SurfaceKind::HoverCard,
    gap: 10,
    describes: Describes::WhileOpen,
    trigger_role: Some("button"),
    trigger_generated_id: true,
    press_closes: false,
    close_on_scroll: false,
    caller_wins: false,
    mount_with_open: false,
};

/// The chart tooltip's configuration ([`crate::chart::ChartTooltip`]): a tooltip-kind content that the chart opens
/// itself, with no trigger. The gap is the offset from the data point, and no scroll closes it (the engine and the
/// placement script both follow the page's scroll).
pub(crate) const CHART_TOOLTIP: HoverSurfaceConfig = HoverSurfaceConfig {
    kind: SurfaceKind::Tooltip,
    gap: 10,
    describes: Describes::Always,
    trigger_role: None,
    trigger_generated_id: false,
    press_closes: false,
    close_on_scroll: false,
    caller_wins: true,
    mount_with_open: true,
};

/// The id an anchor element and its content share: the content's own id, plus `anchor_key` when the anchor is a
/// point that moves between keys (empty for a trigger).
fn anchor_id(content_id: &str, anchor_key: &str) -> String {
    if anchor_key.is_empty() {
        content_id.to_string()
    } else {
        format!("{content_id}-{anchor_key}")
    }
}

#[derive(Clone, Copy)]
struct HoverSurfaceCtx {
    open: Memo<bool>,
    set_open: Callback<bool>,
    // Pointer delays (`delay` / `close_delay`); focus and Escape bypass them
    timers: HoverTimers,
    config: HoverSurfaceConfig,
    // The content's DOM id, which the trigger's `anchor-name` and ARIA relation are keyed off
    content_id: Signal<String>,
}

/// The props of [`HoverSurface`].
#[derive(Props, Clone, PartialEq)]
pub(crate) struct HoverSurfaceProps {
    pub(crate) config: HoverSurfaceConfig,
    pub(crate) open: ReadSignal<Option<bool>>,
    #[props(default)]
    pub(crate) default_open: bool,
    #[props(default)]
    pub(crate) on_open_change: Callback<bool>,
    #[props(default)]
    pub(crate) disabled: ReadSignal<bool>,
    pub(crate) delay: ReadSignal<u64>,
    pub(crate) close_delay: ReadSignal<u64>,
    #[props(extends = GlobalAttributes)]
    pub(crate) attributes: Vec<Attribute>,
    pub(crate) children: Element,
}

/// The root: owns the open state and the timers, and exposes them to its trigger and content.
#[component]
pub(crate) fn HoverSurface(props: HoverSurfaceProps) -> Element {
    // Install the shared anchor-positioning stylesheet (`top_layer`'s `ensure_anchor_positioning_styles`)
    // from this always-mounted root, well before the first open: CSS Anchor Positioning's `anchor()`
    // resolution needs the stylesheet to have been part of the document for one full rendering lifecycle
    // before the very first anchored element measures against it, and installing it only from
    // `use_anchor_position_fallback` (called once the content first opens) leaves a narrow window where a
    // cold first open wrongly trips the JS fallback. Mirrors `scroll_lock.rs`'s
    // `ensure_scrollbar_gutter_baseline`, called from every scroll-lock-capable root.
    #[cfg(not(feature = "native"))]
    use_effect(crate::top_layer::ensure_anchor_positioning_styles);

    let (open, set_open) = use_controlled(props.open, props.default_open, props.on_open_change);
    let content_id = use_unique_id();
    let timers = use_hover_timers(
        open,
        set_open,
        props.disabled,
        props.delay,
        props.close_delay,
    );

    // Escape closes an open surface wherever focus is, and cancels a pointer's open delay (the dismiss
    // core, [`crate::dismiss::Policy::ESCAPE`]): a hover surface has no press or focus arm, because the
    // pointer leaving or the trigger blurring already closes it.
    use_hover_dismiss(content_id, timers);

    let config = props.config;
    use_context_provider(|| HoverSurfaceCtx {
        open,
        set_open,
        timers,
        config,
        content_id,
    });

    // Owned by this component: open/disabled state wins over a caller's own attributes (row 93's
    // duplicate-attribute hazard).
    let attributes = merge_attributes(vec![
        props.attributes,
        attributes!(div {
            ..state_attrs::open(open()),
            ..state_attrs::presence(state_attrs::Flag::Disabled, (props.disabled)()),
        }),
    ]);

    rsx! {
        div { ..attributes, {props.children} }
    }
}

/// The props of [`HoverSurfaceTrigger`].
#[derive(Props, Clone, PartialEq)]
pub(crate) struct HoverSurfaceTriggerProps {
    #[props(default)]
    pub(crate) id: ReadSignal<Option<String>>,
    #[props(default)]
    pub(crate) r#as: Option<Callback<AsChild, Element>>,
    #[props(extends = GlobalAttributes)]
    pub(crate) attributes: Vec<Attribute>,
    pub(crate) children: Element,
}

/// The trigger: opens the surface on hover (after the root's delay) and on keyboard focus.
#[component]
pub(crate) fn HoverSurfaceTrigger(props: HoverSurfaceTriggerProps) -> Element {
    let ctx: HoverSurfaceCtx = use_context();
    let config = ctx.config;

    // The element's own id: the caller's, else (for a surface that wants one) a generated one. `config` is a
    // constant of the component, so the hook count never changes across renders of one instance.
    let id = if config.trigger_generated_id {
        let generated = use_unique_id();
        Some(use_id_or(generated, props.id)())
    } else {
        (props.id)()
    };

    // Pointer events wait `delay` / `close_delay`; focus, blur and Escape are keyboard-driven and never do
    // (`HoverTimers`' doc). Hover is a mouse's (and a pen's): a tap fires compatibility `mouseenter`
    // events that carry no pointer type, so the open side reads `pointerenter` and ignores `touch`
    // (Base UI `useHoverReferenceInteraction`, backlog row 478).
    let handle_pointer_enter = move |event: PointerEvent| {
        if event.pointer_type() != "touch" {
            ctx.timers.pointer_enter();
        }
    };
    let handle_mouse_leave = move |_: Event<MouseData>| ctx.timers.pointer_leave();

    // A press on the trigger closes the surface (Base UI `closeOnClick`) when the config says so. The focus
    // that the same press moves onto the trigger must not reopen it: only keyboard focus opens (Base UI
    // `useFocus` `visibleOnly`), so the press marks the next focus as its own and the `click` that ends
    // the press (after the focus, also for a touch tap, whose compatibility mouse events follow
    // `pointerup`) or a cancelled pointer clears the mark.
    let mut pressed = use_signal(|| false);
    let handle_focus = move |_: Event<FocusData>| {
        if !*pressed.peek() {
            ctx.timers.focus();
        }
    };
    let handle_blur = move |_: Event<FocusData>| {
        pressed.set(false);
        ctx.timers.blur();
    };
    // Escape closes the surface wherever focus is (the root's dismiss layer); the trigger takes it itself
    // while the surface is open or about to open and no layer is on the page yet.
    let handle_keydown = move |event: KeyboardEvent| {
        ctx.timers.escape(&event);
    };

    let open = (ctx.open)();
    let describes = match config.describes {
        Describes::Always => true,
        Describes::WhileOpen => open,
    };
    let press = if config.press_closes {
        attributes!(div {
            onpointerdown: move |_: PointerEvent| {
                pressed.set(true);
                ctx.timers.dismiss();
            },
            onclick: move |_: Event<MouseData>| pressed.set(false),
            onpointercancel: move |_: PointerEvent| pressed.set(false),
        })
    } else {
        Vec::new()
    };
    let owned = attributes!(div {
        id: id,
        tabindex: "0",
        role: config.trigger_role,
        "aria-describedby": describes.then(|| ctx.content_id.cloned()),
        onpointerenter: handle_pointer_enter,
        onmouseleave: handle_mouse_leave,
        onfocus: handle_focus,
        onblur: handle_blur,
        onkeydown: handle_keydown,
        ..state_attrs::popup_open(open),
    });
    // Ties the trigger to the content's `position-anchor` so the content's `[data-side]` CSS resolves
    // relative to this trigger once the content is in the top layer. The caller's attributes fold into the
    // one `style` (`top_layer::anchored_trigger_attributes`), never a second `style` beside a raw spread.
    // Precedence is the config's (`caller_wins`); the caller's listeners run beside ours either way.
    let content_id = ctx.content_id.cloned();
    let merged = if config.caller_wins {
        let merged = merge_attributes(vec![owned, press, props.attributes]);
        crate::top_layer::anchored_trigger_attributes(&content_id, merged)
    } else {
        let attributes =
            crate::top_layer::anchored_trigger_attributes(&content_id, props.attributes);
        merge_attributes(vec![attributes, owned, press])
    };

    if let Some(dynamic) = props.r#as {
        dynamic.call(AsChild::new(merged, props.children))
    } else {
        rsx! {
            div { ..merged, {props.children} }
        }
    }
}

/// The props of [`HoverSurfacePointAnchor`].
#[derive(Props, Clone, PartialEq)]
pub(crate) struct HoverSurfacePointAnchorProps {
    /// The anchor's key, the same as the content's `anchor_key`: it is part of the anchor's name, so a new key
    /// re-binds the content (and re-runs the placement script on an engine without anchor positioning).
    #[props(default)]
    pub(crate) anchor_key: String,
    /// The anchor's own attributes; its position is the caller's, as `style`.
    #[props(extends = GlobalAttributes)]
    pub(crate) attributes: Vec<Attribute>,
}

/// An element that is the surface's anchor in place of a trigger: the caller positions it (a point on a chart),
/// the content is placed beside it. It carries the anchor name, nothing else.
#[component]
pub(crate) fn HoverSurfacePointAnchor(props: HoverSurfacePointAnchorProps) -> Element {
    let ctx: HoverSurfaceCtx = use_context();
    let anchor = anchor_id(&ctx.content_id.cloned(), &props.anchor_key);
    let attributes = crate::top_layer::anchored_trigger_attributes(&anchor, props.attributes);
    rsx! {
        div { ..attributes }
    }
}

/// The props of [`HoverSurfaceContent`].
#[derive(Props, Clone, PartialEq)]
pub(crate) struct HoverSurfaceContentProps {
    #[props(default)]
    pub(crate) id: ReadSignal<Option<String>>,
    #[props(default = ContentSide::Top)]
    pub(crate) side: ContentSide,
    #[props(default = ContentAlign::Center)]
    pub(crate) align: ContentAlign,
    /// Keeps the content in the DOM, hidden, while it is closed.
    #[props(default = false)]
    pub(crate) force_mount: bool,
    /// The key of the anchor the content is bound to, for a [`HoverSurfacePointAnchor`] (empty: the trigger).
    #[props(default)]
    pub(crate) anchor_key: String,
    #[props(extends = GlobalAttributes)]
    pub(crate) attributes: Vec<Attribute>,
    pub(crate) children: Element,
}

/// The content: mounted while the surface is open (and for its exit animation), anchored to the trigger.
#[component]
pub(crate) fn HoverSurfaceContent(props: HoverSurfaceContentProps) -> Element {
    let ctx: HoverSurfaceCtx = use_context();

    // The content's id is the trigger's `anchor-name` key and ARIA target (`ctx.content_id`), which
    // `use_id_or` keeps synced to a caller-supplied id.
    let id = use_id_or(ctx.content_id, props.id);

    let render = use_animated_open(id, ctx.open);

    // `HoverSurfaceContentRendered` is a real component (not a plain fn) so it, and the hooks it calls
    // (`use_popover_shown_while_mounted` on the browser arm), get a fresh scope each time `render()`
    // mounts or unmounts it, matching the element's actual DOM lifetime. A plain fn called conditionally
    // from this `rsx!` would attribute those hooks to this component's scope, where `render()` toggling
    // would change the hook count across renders (`dev-docs/archive/research/phase4-spike-findings.md`
    // Construction B; `popover.rs`'s `PopoverContentRendered`).
    // `force_mount` keeps the content in the DOM while it is closed, as a dormant instance:
    // `use_animated_open` still decides when it is *shown* (open, and for its exit animation), and `shown`
    // is the instance's key, so the content is remounted at each of those edges -- one whose exit
    // animation has finished leaves the top layer by being replaced, exactly as an unmounted one does,
    // and never stays a closed panel that is still painted.
    let shown = render() || (ctx.config.mount_with_open && (ctx.open)());
    rsx! {
        if shown || props.force_mount {
            HoverSurfaceContentRendered {
                key: "{shown}",
                dormant: !shown,
                id: id.cloned(),
                open: ctx.open,
                set_open: ctx.set_open,
                side: props.side,
                align: props.align,
                anchor_key: props.anchor_key,
                attributes: props.attributes,
                children: props.children,
            }
        }
    }
}

/// Promotes the content to the top layer via `popover="manual"` so it escapes clipping and transformed
/// ancestors (`dev-docs/archive/research/phase4-spike-findings.md` experiment 7). `manual`, not `auto`: the
/// trigger's hover, focus and Escape handlers own the whole open/close lifecycle, and `auto`'s light
/// dismiss would race our own signal. `PanelSync::WhileMounted` keeps the popover shown while the element
/// is mounted and never hides it from the closing path, so a CSS exit animation plays on an element that
/// is still in the top layer (`top_layer::use_popover_shown_while_mounted`, backlog row 19); dropping
/// `render()` removes the element and takes it out of the top layer.
///
/// `anchor_id` is the content's own `id`: the trigger's `anchor-name` is keyed off `ctx.content_id`. The
/// arrow reads the engine's placement contract (`data-placed-side`, `--dx-anchor-offset-x/-y`) with no
/// measurement of its own. `top_layer::anchored_content_attributes` writes `data-dx-anchored`, the
/// attribute the engine's anchor stylesheet selects on; an attribute, never a `Styles::`-routed class:
/// `manganis-core`'s `css_module_parser` does not scope class selectors inside `@supports` bodies
/// (`dev-docs/issues/css-module-supports-scoping.md`).
///
/// On the native (Blitz) arm there is neither the `popover` attribute nor `document::eval`
/// (`dev-docs/reference/platform-rationale.md` Caveat 2): a plain, always-in-flow div, visible exactly when
/// the parent mounts it.
#[component]
fn HoverSurfaceContentRendered(
    /// Whether the content is a dormant (force-mounted, closed) instance.
    dormant: bool,
    /// The DOM id of the content element.
    id: String,
    /// Whether the surface is open. Sets `data-open` / `data-closed`, and keeps the popover shown.
    open: Memo<bool>,
    /// Sets the open state; called when the browser closes the content's popover.
    set_open: Callback<bool>,
    /// Side of the trigger to place the content.
    side: ContentSide,
    /// Alignment of the content relative to the trigger.
    align: ContentAlign,
    /// The key of the point anchor the content is bound to (empty: the trigger).
    anchor_key: String,
    /// Extra HTML attributes for the content element.
    attributes: Vec<Attribute>,
    /// The content's children.
    children: Element,
) -> Element {
    let ctx: HoverSurfaceCtx = use_context();
    let config = ctx.config;

    #[cfg(not(feature = "native"))]
    let attributes = {
        let kind = match config.kind {
            SurfaceKind::Tooltip => crate::top_layer::AnchorKind::Tooltip,
            SurfaceKind::HoverCard => crate::top_layer::AnchorKind::HoverCard,
        };
        let attributes = crate::top_layer::use_anchored_panel(
            crate::top_layer::AnchoredPanel {
                id: id.clone(),
                open: open.into(),
                set_open,
                popover: crate::top_layer::PopoverKind::Manual,
                sync: crate::top_layer::PanelSync::WhileMounted,
                placement: crate::top_layer::AnchoredPlacement::Anchored {
                    anchor_id: anchor_id(&id, &anchor_key),
                    side,
                    align,
                    gap: config.gap,
                    kind,
                },
                // Owned by this component: role and the open state win over a caller's own attributes (row 93).
                owned: attributes!(div {
                    role: "tooltip",
                    ..state_attrs::open(open.cloned()),
                    "data-side": side.as_str(),
                    "data-align": align.as_str(),
                    hidden: dormant,
                }),
            },
            attributes,
        );
        // Any scroll closes a tooltip (`top_layer::use_close_on_scroll`'s doc).
        if config.close_on_scroll {
            crate::top_layer::use_close_on_scroll(
                id.clone(),
                id.clone(),
                open,
                crate::top_layer::ScrollClose::AnyScroll,
                set_open,
            );
        }
        attributes
    };
    #[cfg(feature = "native")]
    let attributes = {
        let _ = (set_open, config, anchor_key);
        // Owned by this component: role and the open state win over a caller's own attributes (row 93).
        merge_attributes(vec![
            attributes,
            attributes!(div {
                role: "tooltip",
                ..state_attrs::open(open.cloned()),
                "data-side": side.as_str(),
                "data-align": align.as_str(),
                hidden: dormant,
            }),
        ])
    };

    // Hoverable content (WCAG 1.4.13): with a `close_delay` above 0 the pointer can travel onto the
    // content, which holds it open; leaving it starts the same close as leaving the trigger. Both share the
    // root's timers, so a pointer crossing trigger -> content or back always has exactly one close pending.
    let timers = ctx.timers;

    rsx! {
        div {
            id,
            onmouseenter: move |_| timers.hold(),
            onmouseleave: move |_| timers.pointer_leave(),
            ..attributes,
            {children}
        }
    }
}
