---
id: 523
title: "Sheet, Drawer and the modal Popover still enter with a keyframe: a close in the middle of that entry cancels it and the exit keyframe starts from the fully open pose"
status: "PARTLY BUILT 2026-11-27, on main since PR #203 (the batch of 2026-11-27; the owner's go: \"Ok\"). The…"
size: "S."
area: overlays
updated: 2026-11-29
---

# Row 523: an edge or floating overlay closed in the middle of its keyframe entry

## Item

The modal dialog family's entry is a transition again (row 516, changed 2026-11-14), so a close mid-entry reverses it.
Sheet and Drawer (`--dx-edge-enter` / `--dx-edge-exit`) and the modal Popover and the other floating panels
(`--dx-floating-enter` / `--dx-floating-exit`) still enter and exit with `@keyframes` pairs in
`preview/assets/dx-components-theme.css`. A close while the entry keyframe is still playing removes `data-open`,
which cancels the entry; the exit keyframe then starts from its own 0% (the fully open pose), so a half-slid sheet
jumps to the open position and slides out from there. It does not snap shut (the exit is a keyframe of its own, so
`use_dialog_open_driver` finds a running animation), but the jump is visible for a close in the first part of the
slide. Found 2026-11-15 by the dialog lane, which did not touch it.

## Status / trigger

PARTLY BUILT 2026-11-27, on main since PR #203 (the batch of 2026-11-27; the owner's go: "Ok"). The remainder below goes
with row 456 (owner 2026-11-29, asked whether to build it before the ports: "Keep both after the ports").

Built: the `<dialog>` panels the modal driver renders (`use_dialog_open_driver` lands `data-open` a frame after
`showModal()`) enter and exit with one transition, so a close in the middle of the entry reverses it from where the
panel is. `preview/assets/dx-components-theme.css`: a `<dialog>` edge panel (Sheet, Drawer) transitions `translate`
between the side's resting pose and `translate: 0 0`; a modal Popover (`dialog[data-dx-surface="floating"]` without
`[popover]`) transitions `opacity`, `scale` and `translate` between the pose `dx-pop-in` starts from and the open pose;
each takes the duration and curve of the state it goes to, and reduced motion swaps in
`--dx-motion-duration-reduced`. `preview/src/components/drawer/style.css` lists `translate` in its transition (its rule
outranks the recipe's zero-specificity one) and keeps the entry rule off `[data-dragging]`. The drawer and sheet
`docs.md` and the module doc of `primitives/src/drawer.rs` describe the transition. `overlay-entry-motion.spec.ts` has
a mid-entry case for the Sheet's right side, the Drawer and the modal Popover (the close lands when the panel is
half-way in; the panel's distance from its open pose never shrinks by more than 15% of the travel afterwards). Each case was run 3 times on the release build against the tree (9 of 9 pass) and
against a scratch copy that forces the old keyframes back (9 of 9 fail on the jump).

Not built, and why: `primitives/src/sheet.rs` does not exist (the Sheet is a preview component on `DialogContent`, so
its change is CSS only), and `use_animated_open` is untouched to keep clear of row 456. So a non-modal floating panel
(Popover without `modal`, the hover surfaces, menus, Select, Combobox) and a non-`<dialog>` edge panel still enter
with a keyframe and still jump to the open pose when closed in the middle of the entry. That remainder needs the
delayed `data-open` state from `use_animated_open` and goes with row 456.

Proof (2026-11-27, release build): `overlay-entry-motion` 18, `drawer` 29, `drawer-snap` 13, `drawer-non-modal` 6,
`sheet` 9, `popover` 23 pass (the file-name filters also matched `executor-popover` 3 and `oracle/tier2-html/global-stylesheet` 3, which
pass too; 104 tests, no failure, no skip).

## Size

S.

## Detail

- **The construction.** The same as the dialog's: the overlay's own `data-open` lands a frame after it starts being
  rendered (`use_dialog_open_driver` already returns that state for every `showModal()` consumer; the non-modal
  floating panels need the same delayed state from `use_animated_open`), and the entry becomes a `transition` from
  the rendered base pose that a close reverses. The keyframe pairs go, the side tokens stay as the transition's start
  values. No `@starting-style`. `data-entering` (`state_attrs::OpenState`) is the state its transition start keys on.
- **Proof.** `overlay-entry-motion.spec.ts`'s "a close in the middle of the entry" case runs for one Sheet side, the
  Drawer and the modal Popover; the per-frame opacity recordings keep the entry itself pinned.
- **Files.** `preview/assets/dx-components-theme.css`, `primitives/src/lib.rs` (`use_animated_open`),
  `primitives/src/popover.rs`, `primitives/src/sheet.rs`, `primitives/src/drawer.rs`, `playwright/overlay-entry-motion.spec.ts`, CHANGELOG.
