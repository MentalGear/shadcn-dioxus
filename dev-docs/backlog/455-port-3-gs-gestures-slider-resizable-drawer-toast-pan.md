---
id: 455
title: "Port 3.GS: gestures and toast (L21, L28-L30, O1, O3, O5 with the pan behaviour, V17)"
status: "APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript…"
size: "L"
area: primitives
js-grant: js_file_bytes=3530 (193 lines at 18.3 bundle bytes per source line, relocated lines, root doc section 5.4; the main loop's grant row at the merge base is the number the gate reads)
adds: [pan]
updated: 2026-12-01
---

# Row 455: Port 3.GS: gestures and toast (L21, L28-L30, O1, O3, O5 with the pan behaviour, V17)

## Item

Port the gesture and toast blocks: L30 and L21 (Slider's and Resizable's drag starts in rsx and ends by a window `up` fact: the start is the rsx `pointerdown` that mints a **gesture epoch** carried by every per-move frame on the bridge session, and the end and cancel settle by dropping the per-gesture subscription; Resizable reads the container rect on the same channel as its deltas; this closes [bug row 475](./done/475-bug-resizable-and-slider-drag-frames-leak-into-the-next-drag-on-desktop.md), which is filed first and reproduced first), L28, L29, O1 (a `hotkey` consumer, which this row builds if 3.OV has not; its F6 `prevent` is a category (a) platform rule row), O3 (G, a declared pending state), O5 (`pan`: builds the module, recogniser, capture and click suppression, output through `set`) and V17. Why: one channel for every gesture's start, move and end, because on desktop rsx and bridge events are unordered.

Part of the [row 434](./434-javascript-in-typescript-modules-not-rust-strings.md) step 3 plan; source: [`sync-js-root-2026-10-26.md`](../research/sync-js-root-2026-10-26.md) section 5.4 (candidate rows) and the ledger of section 3.3.

## Status / trigger

APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript removed per hour.

## Size

L

## Detail

- **Files owned:** `drawer.rs`, `pointer.rs`, `move_interaction.rs`, `toast.rs`, `ts/behaviours/pan.ts`, `bridge/behaviours/pan.rs`, `primitives/conformance/behaviours/pan.json`, `ts/behaviours/hotkey.ts`, `bridge/behaviours/hotkey.rs` and `primitives/conformance/behaviours/hotkey.json` (only if 3.OV has not built them), the photo-wall demo. Must not touch `carousel/`, `chart.rs`, `context_menu.rs`.
- **Depends on:** [row 452](./452-port-3-pl-placement-anchor-fallback-and-the-paint-safe-gate.md) (O3 needs the pending CSS), [row 448](./done/448-phase-0-3-proof-port-a-focus-trap-and-otpfilter.md) (landed) (the registry macro and `site!`; this row builds `hotkey` for O1 unless 3.OV has), [row 447](./447-phase-0-7-the-order-runtime.md) (one pump, the gesture epoch and the vdom carrier), [row 444](./444-gate-half-of-lane-3-0b-grants-bans-and-witness-presence.md); an `adds: [pan]` row (and `[hotkey]` if this row builds it for O1).
- **Proof:** The witness per `pan` effect (capture, click suppression); drawer, slider, resizable, toast specs on a release build; the touch specs.
- **Hours (inferred):** 17 (unchanged by round 7: the gesture epoch replaces the port; 16 after round 5, 13 before it); removes about 246 lines, relocates 193 (15 per hour).
- **Decision contract (row 509):** each behaviour this row adds has its `decide` in Rust and a TypeScript adapter only ([row 509](./509-rust-decision-contract.md)). The `js-grant` above is a ceiling inferred before that rule; the row re-measures it when it opens.
- **The public gesture primitive (row [548](./548-public-gesture-primitive-an-axis-with-snap-points.md), approved 2026-12-01):** the recogniser this row builds is the base of `use_gesture`, an axis with snap points, built with this row; Toast and the Drawer move onto it.
