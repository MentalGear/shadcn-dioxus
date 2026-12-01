---
id: 552
title: "The draftable library: rules as prop types (Href, Label), the colour contract with derived contrast, and the draft_prelude facade"
status: "APPROVED 2026-12-01 with row 551, whose construction the owner approved that day (\"I approve, make…"
size: "M (inferred)."
area: primitives
updated: 2026-12-01
---

# Row 552: The draftable library

## Item

The library half of row [551](./551-drafting-user-and-llm-generated-ui-compiled-in-the-browser.md) (drafting user- and
LLM-generated UI). Each part makes a rule hold by construction, for every user of the library, not only for drafts.

1. **Rules as prop types.** A rule a component's input must obey is a type in its public API, so `rustc` enforces it
   for hand-written code and for drafts alike.
   - `Label`: a non-empty accessible label, used wherever a component requires one. Row
     [548](./548-public-gesture-primitive-an-axis-with-snap-points.md)'s action snaps are the first users.
   - `Href`: a link target that refuses `javascript:` and other script-bearing schemes when it is constructed, used by
     every prop that takes a URL.
   - Each change goes through `check-public-api` and the changelog. A renamed prop keeps a `#[deprecated(note =
     "renamed to …")]` alias, so `rustc` warns, and `rustfix` migrates code and stored drafts alike.
2. **The colour contract.** Contrast is the stylesheet's responsibility (owner 2026-12-01: "Wouldnt that be css
   responsbility, which can be freely styled or use the new css contract or computed(color) rules?").
   - Colours are theme tokens in pairs: each background token has its foreground token, as `--card` and
     `--card-foreground` already do.
   - A custom background derives its foreground: `contrast-color()` where the engine has it, and otherwise relative
     colour syntax (`oklch(from var(--bg) …)`) choosing a light or dark ink from the background's lightness.
   - The tokens are registered with `@property` (`syntax: '<color>'`), so a value that is not a colour is rejected by
     CSS itself.
   - Text over an image, whose pixels CSS cannot read, takes a scrim token.
   - Each engine's support for `contrast-color()`, relative colour syntax and `@property` is confirmed with a source
     and a date before it is relied on.
3. **`draft_prelude`, the facade a draft compiles against.** It is a crate that re-exports exactly what a draft may
   use: our components and their types, and Dioxus's authoring API (`rsx!`, `#[component]`, signals, hooks, event
   types).
   - It leaves out everything that reaches outside the draft: `document::eval`, `web_sys`, `js_sys`, and any network
     or storage access.
   - In row 551's edit mode it is the only crate passed to `rustc`, so its export list is the draft's list of
     capabilities. A draft cannot name anything else.
   - A gate keeps the list explicit: every re-export is listed in a committed file, and a new one needs an entry there.

## Status / trigger

APPROVED 2026-12-01 with row 551, whose construction the owner approved that day ("I approve, make sure all is
properly documented"). After the ports, before row 551.

## Size

M (inferred).

## Detail

- **Proof.**
  - `Label`: a component that requires a label cannot be called without one; a compile-fail test shows it.
  - `Href`: constructing one from `javascript:alert(1)` is refused, and a unit test lists the refused schemes.
  - The colour contract:
    - a spec reads the computed foreground over a custom light background and a custom dark one, and each meets
      WCAG AA contrast;
    - a non-colour token value is rejected.
  - `draft_prelude`: a draft that names `web_sys` or `document::eval` fails to compile against it; the export-list gate
    is red on an unlisted re-export.
- **Residue.**
  - Each rule type is an API change for existing callers, made through deprecation.
  - Contrast over a photo depends on the scrim token, not on the photo.
