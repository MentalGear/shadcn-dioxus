---
id: 528
title: "HoverSurface: Tooltip and HoverCard as one root, trigger and content, configured by one struct"
status: "LANDED in PR #203 (the batch of 2026-11-27) On main since PR #203 (the batch of 2026-11-27). The…"
size: "M: one new module…"
area: overlays
updated: 2026-11-29
---

# Row 528: HoverSurface, Tooltip and HoverCard as one surface

## Item

`tooltip.rs` (670 lines) and `hover_card.rs` (601 lines) are two copies of one hover-opened surface: a root that owns
the open state, a trigger that opens it on hover or focus after a delay, and content that `top_layer::use_anchored_panel`
places (row 519). Both already share the timers (`hover_timers.rs`, row 519) and the panel hook. Build one `HoverSurface`
root, trigger and content with a config struct (delays, which inputs open it, whether the content is hoverable, the ARIA
relation: `aria-describedby` for a tooltip, none for a hover card), and make `Tooltip` and `HoverCard` thin wrappers
over it with their public APIs unchanged. The first of [row 519](./519-anchored-panel-recipe-one-hook.md)'s
"Further candidates" (about 250 lines, about 5 h, low risk, inferred there). Row
[523](../523-edge-and-floating-close-mid-entry-under-a-keyframe.md) touches the same recipes and goes in the same lane.
Row [517](./517-chart-tooltip-on-the-tooltip-layer.md) (the chart tooltip on the `Tooltip`'s content layer with a point
anchor) follows it and builds on the content half.

## Status / trigger

LANDED in PR #203 (the batch of 2026-11-27) On main since PR #203 (the batch of 2026-11-27). The owner's go: "Ok" to the batch of 2026-11-27.
APPROVED 2026-11-14 (owner: "I approve your recommendation for generalizing the components and tooltip as well").

What exists on main: `primitives/src/hover_surface.rs` (a private module, registered in `lib.rs`; its anchor-point and content pieces are `pub(crate)` for the chart tooltip, row 517) holds `HoverSurface`,
`HoverSurfaceTrigger` and `HoverSurfaceContent`, configured by a `HoverSurfaceConfig` (`TOOLTIP`, `HOVER_CARD`): the
engine kind, the gap, when the trigger carries `aria-describedby` (always for a tooltip, while open for a hover card),
the trigger's `role` and generated `id`, whether a press closes (and keyboard-only focus opens), whether any scroll
closes, and whose attribute wins a clash on the trigger (`caller_wins`: the caller's for a tooltip, the surface's own
for a hover card, row 93). `tooltip.rs` and `hover_card.rs` forward their props to it and hold no root, trigger or
content logic; their public props are unchanged. One SSR unit test per component pins the trigger's `tabindex`
precedence. The Tooltip trigger allocates no unique id of its own (only the HoverCard's did before), and the Tooltip
content takes its id from the root's id, so the trigger's `aria-describedby` and the content's `id` agree on the
server render too.

Proof (2026-11-27, on the lane before the merge): `cargo test -p dioxus-primitives --lib` 1169 passed, 0 failed, 1 ignored (the two precedence tests
included); `scripts/check-public-api.sh` OK, snapshot unchanged (4149 items); clippy `-D warnings` clean on the default
and the `native` arms; `scripts/registry-install-smoke.sh --only tooltip,hover_card` OK, 2/2 components (host target;
the wasm32 target cannot resolve `core` in the smoke's scratch directory, a toolchain lookup outside this row); on a
release build `tooltip` (17), `hover-card` (12), `hover-card-force-mount` (5), `dismiss-parity` (61),
`anchored-close-clip` (12) and `oracle/tier2-html/top-layer` (95 passed, 8 skipped by their own conditions) all pass.
No spec or snapshot reads a generated tooltip id.

## Size

M: one new module, `primitives/src/hover_surface.rs` (the name is a proposal; the lane may choose another), beside `tooltip.rs` and `hover_card.rs`, the two components reduced to wrappers, no public API change
(`scripts/check-public-api.sh` stays unchanged), the install smoke for both components.

## Detail

- **What pins behaviour:** `playwright/tooltip.spec.ts`, `hover-card.spec.ts`, `hover-card-force-mount.spec.ts`,
  `dismiss-parity.spec.ts`, `anchored-close-clip.spec.ts`, `oracle/tier2-html/top-layer.spec.ts`; the unit tests in
  `tooltip.rs` (an SSR open tooltip with one folded `style`) and `hover_card.rs`. The lane reads them before it moves
  code.
- **Proof:** those specs and unit tests stay green on a release build, the public API snapshot is unchanged, the
  install smoke passes for `tooltip` and `hover_card`, and the two component files hold no root, trigger or content logic
  of their own.
