---
id: 517
title: "Chart tooltips are confined to the chart box and get pushed around in small charts: build them on the Tooltip's content layer with a point anchor"
status: "LANDED in PR #203 (the batch of 2026-11-27) APPROVED 2026-11-14; on main since PR #203 (the batch…"
size: "M (inferred)."
area: primitives
updated: 2026-11-29
---

# Row 517: the chart tooltip on the Tooltip's content layer

## Item

`primitives/src/chart/components/tooltip.rs` places the tooltip inside the chart container: beside the point, flipped
at the chart's right and bottom edge, then clamped into the chart box, from a rect it measures over the bridge on every
open. In a small chart the box is tight and the tooltip covers the point. The owner asks whether it can overlay above
its container and whether the library's `Tooltip` can be used directly.

## Status / trigger

LANDED in PR #203 (the batch of 2026-11-27) APPROVED 2026-11-14; on main since PR #203 (the batch of 2026-11-27; see "What was built"). The tooltip escapes the chart box by default and takes the `Tooltip`'s Escape scope. It builds on rows 519 and 449, which shape the layer it sits on, and on row [528](./528-hoversurface-tooltip-and-hovercard-as-one-surface.md) (`HoverSurface`), whose content half it uses.

## Size

M (inferred).

## Detail

- **The construction.** The chart renders a point anchor (an element at the active point or the pointer) and the
  tooltip is the `Tooltip`'s content layer anchored to it: the top layer (`top_layer::use_popover_shown_while_mounted`),
  CSS anchor positioning with the library's fallback (`use_anchor_position_fallback`), the viewport as the boundary.
  The chart keeps what the `Tooltip` component does not fit: it drives `open` itself (no hover delay, no trigger
  element to describe) and its content changes per point. Where anchor positioning holds, the tooltip follows its
  anchor through a scroll and the per-open measurement goes away; in the fallback it hides on scroll (owner
  2026-11-14).
- **Decided before the build (owner 2026-11-28, option A).** The slide between points (`data-motion`) is kept: one
  point-anchor element moves between points with a CSS transition and the tooltip is anchored to it, so engines without
  anchor positioning jump between points instead of sliding. Built after row 528 (the HoverSurface the tooltip layer is
  part of). Escaping the chart box deviates from Recharts' `allowEscapeViewBox: false`; the opt-out prop carries that
  name.
- **From the audit** ([overlay layering audit](../../research/overlay-layering-audit-2026-11-14.md)). Three small props on
  `Tooltip` (an inert anchor, no ARIA linkage, no trigger handlers); the Escape-scope decision (the Tooltip's dismiss
  layer is document-wide); the fallback's anchor that moves while open (placement re-runs only on dependency change
  and does not track a moving anchor); and the open question of the slide.
- **Proof.** A spec with the chart inside a clipping ancestor and inside a scrolling one: the tooltip is fully
  visible, stays in the viewport, and hides or follows on scroll.

## What was built (2026-11-28, on main in PR #203)

- **The construction.** `ChartTooltip` dispatches on `allow_escape_view_box` (default `true`, Recharts' `allowEscapeViewBox`,
  inverted default). `true`: `ChartTooltipLayer` renders a `HoverSurface` root (`display: contents`, the `CHART_TOOLTIP`
  config: no scroll close, `mount_with_open`), one `HoverSurfacePointAnchor` (`data-slot="chart-tooltip-anchor"`, an
  absolutely positioned 0x0 element at the point in the chart's grid area, its `left`/`top` written inline) and one
  `HoverSurfaceContent` (side right, align start) whose anchor name is `--dxa-<id>-p<index>`. `false`: the old component,
  unchanged, as `ChartTooltipInBox`. Both share `tooltip_body` for the label and rows. `HoverSurfacePointAnchor` and the
  content's `anchor_key` are `pub(crate)`; `Tooltip`'s and `HoverCard`'s props and behaviour did not change
  (`mount_with_open` is `false` for both).
- **The slide (owner 2026-11-28, option A).** The anchor transitions `left`/`top` on the chart's motion token while
  `data-motion="true"` (from the second open render on, so a tooltip that has just opened sits at its point); the content
  follows its anchor through CSS anchor positioning. Reduced motion shortens the transition to the reduced token (a jump).
  `@supports not (anchor-name: --a)` turns the transition off.
- **Where anchor positioning is missing.** The placement script puts the content beside the data point and the tooltip
  jumps from point to point: the anchor's name carries the datum index, so the script (whose dependencies include the
  anchor id) re-installs per point. It follows the data point, not the pointer's continuous y or x (`Follow::Pointer*`
  charts), because the script reads the anchor once per install. The content's top edge is on the point's y in both paths.
- **The vertical offset is 0.** The engine's right-side placement has no vertical gap and any `margin-top` would take the
  box off its two contract spots and hand it to the script, so the box is 10px right of the point (the script's gap) with
  its top edge on the point's y, where the in-box tooltip sat 10px below as well. Near the viewport's bottom the box is
  kept in view (flipped above the point by the engine, or nudged by the script), still beside the point.
- **Behaviour that changed for the default.** A closed tooltip has no element (the content layer unmounts after its exit
  animation; `chart_tooltip_fade` and `chart_tooltip_follow` read `count 0` for closed). The fade is the theme's
  `dx-fade-in`/`dx-fade-out` keyframes on the content, not a transition on an always-rendered box. `data-side-x`/`-y`
  exist only in the opt-out. An open tooltip (`default_index`) is in the server render (`mount_with_open`), held
  transparent by `data-placed="false"` until the chart box is measured. Escape closes it wherever focus is (the
  Tooltip's dismiss scope). It does not hide on scroll: with anchor positioning it follows its anchor, and the script
  follows a scroll too.
- **Proof.** `playwright/chart_tooltip_layer.spec.ts` (new: top layer and beyond the chart box, a clipping and
  transformed ancestor, a scrolling ancestor, Escape, the slide, reduced motion, an engine without anchor positioning),
  the four existing chart tooltip specs (changed where the placement changed), unit tests for both placements, and a
  negative control (the same specs against a copy of the tree whose default is the in-box placement).
- **Server-render parity.** `chart_tooltip_parity` reads the open tooltip's class and indicator from its opening tag (the content layer writes attributes between them), and `polar_parity` reads tooltip presence from the always-rendered point anchor (a closed tooltip has no element).

## Known limits

These are properties of the built design, not work this row still owns.

- The opt-out has no demo, so only a unit test covers it. The fallback follows the data point, not the pointer,
  on `Follow::Pointer*` charts.
