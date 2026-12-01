---
id: 552
title: "The prelude: one model changed only by update, platform-owned state never copied, declared accessibility semantics, rules as types, the colour contract"
status: "APPROVED 2026-12-01, after the ports, before row 551. Row 553 (the docs output) does not wait for…"
size: "L (inferred)."
area: primitives
updated: 2026-12-01
---

# Row 552: The prelude

## Item

`dioxus_primitives::prelude` is the library's recommended authoring surface, for every user. A draft written by a
user or an LLM (row [551](./551-drafting-user-and-llm-generated-ui-compiled-in-the-browser.md)) compiles against it
and nothing else; a hand-written app imports it like any other module, and the full API stays reachable through
explicit paths. The whole design, its map and its sources: [`drafting-ui-one-owner-per-fact-2026-12-01.md`](../research/drafting-ui-one-owner-per-fact-2026-12-01.md). It applies the principle recorded in [`decisions.md`](../decisions.md): **every fact has exactly one
owner, the party that cannot be wrong about it.**

1. **App state is one model, changed only by `update`** (the Elm architecture, with an event log).
   - **Writes.** `update(&mut Model, Msg)` is the only place a write happens. `view(&Model)` can only read. Purity
     and the absence of binding loops come from Rust's `&` versus `&mut`, not from new capability types.
   - **Asynchronous work.** A timer or a request is a command `update` returns; its result arrives as a message.
   - **Clock and randomness** arrive as messages too, so a run is deterministic.
   - **Handlers** only emit messages, such as `onclick: Msg::Delete(i)`. `update` always receives the current model,
     so a stale read cannot be written. That includes a value copied into a closure, because the `i` comes from the
     render and is meant to.
   - **Our components** are offered in their controlled form, bound to model fields. Most already take `value`,
     `open` or `on_open_change`.
   - **The log.** The host keeps the message log, which gives:
     - persistence;
     - undo (the Toast's Undo);
     - replay across a code edit (row 551), instead of restoring a snapshot whose fields may have changed shape;
     - deterministic tests, where a recorded message sequence is a test.
   - **Rendering stays fine-grained** through Dioxus's Stores over the one model.
2. **State the platform owns is never copied.** The browser computes focus (`document.activeElement`), hover,
   scroll position, text selection, input composition and animation timelines. Components react to the platform's
   events when they must decide something, which is row [509](./509-rust-decision-contract.md)'s decision contract,
   and hold no copy. An audit lists every component that copies browser-owned state into Rust today; the item table
   of row [542](./542-one-generated-item-table-read-by-the-gates.md) finds the candidates. Each copy becomes a fix
   row or a recorded exception with its reason.
3. **Accessibility semantics are declared data.**
   - A component's role, name (`Label`) and states are typed data in Rust. That data is the single source.
   - It is rendered into ARIA in the DOM for the web, into AccessKit nodes for the native target, and into the
     identities that tests and agents query, headless.
   - The browser's computed name equals the declared one by the specification, not by a second implementation. The
     accessible-name algorithm gives `aria-labelledby` and `aria-label` precedence over everything else, and
     components emit their declared name that way. A visible label is a text node rendered from the same `Label`,
     pointed at by `aria-labelledby`, so the name the user sees is the accessible name.
   - **The browser is the oracle, in CI.** A Playwright gate compares the browser's computed accessibility tree
     (Playwright's ARIA snapshots) with the declared tree for every compiled variant.
   - Plain elements a draft writes itself (`p`, headings, lists) take their role from the tag through the published
     HTML accessibility mapping. Our table of that mapping is checked by the same gate.
   - Not computed by us: Blitz builds an AccessKit tree in Rust, but `blitz-dom` 0.2.4's is 78 lines that map tags to
     roles, with no ARIA and no names (read 2026-12-01). It cannot be the source, and the declared data does not need
     it.
4. **Rules are types.**
   - `Label`: a non-empty accessible label, wherever a component requires one. Row
     [548](./548-public-gesture-primitive-an-axis-with-snap-points.md)'s action snaps are the first users.
   - `Href`: a link target that refuses `javascript:` and other script-bearing schemes when it is constructed, used by
     every prop that takes a URL.
   - Renames ship as `#[deprecated(note = "renamed to …")]` aliases. `rustc` warns, and `rustfix` migrates code and
     stored drafts alike. Each change goes through `check-public-api` and the changelog.
5. **The colour contract.** Contrast is the stylesheet's responsibility (owner 2026-12-01).
   - Colours are theme tokens in pairs, each background token with its foreground token, as `--card` and
     `--card-foreground` already are. The tokens are registered with `@property` (`syntax: '<color>'`), so CSS itself
     rejects a value that is not a colour.
   - A custom background derives its foreground: `contrast-color()` where the engine has it, and otherwise relative
     colour syntax (`oklch(from var(--bg) …)`) choosing a light or dark ink by the background's lightness.
   - Text over an image takes a scrim token, because CSS cannot read the image's pixels.
   - Each engine's support for `contrast-color()`, relative colour syntax and `@property` is confirmed with a source
     and a date before it is relied on.
6. **The prelude stays small and fully documented.**
   - `#![deny(missing_docs)]` on the prelude, so `rustc` requires a doc comment on every export (`primitives` only
     warns today).
   - **A size budget**, a ratchet gate in the manner of `check-js-volume`: the prelude's generated reference must fit
     in an LLM's context in full, so an LLM never needs to guess a name. For scale, Declare's whole language reference
     is about 21k tokens.
   - **The test harness** drives a headless `VirtualDom` through the declared identities and through messages. Tests
     of a draft and of an app are the same kind of test.

The owner's words (2026-12-01), in order:

- "Ok, but how would docs.md and llm.txt differ?" (row [553](./553-docs-output-one-composer-html-markdown-and-llms-txt.md))
- "Transient UI state … stays inside the components, by design. Is this truly the optimal design?"
- "Let's map all features up to their boundaries where we are not in control anymore, and ensure we solve all at the
  most common root we can access."
- "very well, make sure all is documented properly."

## Status / trigger

APPROVED 2026-12-01, after the ports, before row 551. Row 553 (the docs output) does not wait for it. When the row
opens, read the findings of row 551's Dioxus check of 2026-12-01 first (Stores, signals and the component model), and
repeat that check against the then-current Dioxus.

## Size

L (inferred).

## Detail

- **Dioxus in development, checked 2026-12-01** (the full findings are in row 551's Detail and row
  [525](./525-dioxus-0-8-readiness-ledger.md)).
  - **State.** Stores are a crate on `main` (`dioxus-stores`), and the 0.8 roadmap has "no plans to drastically
    change state management", so a model on Stores is built on stable ground. No official Elm-style API exists to
    collide with.
  - **Timers.** `dioxus-timers` arrives in 0.8.0-alpha.4 (`use_interval`, `use_timeout`, `use_debounce`, `sleep`;
    #6162). The prelude's timer commands are built on it once the library is on 0.8.
  - **Accessibility.** Dioxus has no accessibility data model, and Blitz states AccessKit as a goal at
    0.3.0-beta. The declared semantics are ours to own; the AccessKit rendering is built against the Blitz of its
    day.
  - **Elements.** `rsx!` expands to a const builder with trait-based elements and `define_elements!` (alpha.2).
    Whether the declared semantics render through typed elements is evaluated when the row opens.

- **How this construction was reached** (2026-12-01). Each candidate was taken apart to its root.
  - **Separate capability types for reads and writes** were replaced by Rust's own borrows: the Elm architecture
    makes `&` versus `&mut` the capability.
  - **Effects that write, stale reads through copied values, borrow errors in signal code, component-internal state
    lost on reload, and fields that change shape** were each residue of the capability split. The single model with
    its message log removes all five.
  - **Keeping transient UI state in components** was wrong: the platform owns it. A copy is a second source.
  - **Driving tests through a computed accessibility tree** would reimplement the browser's accessible-name algorithm;
    browsers give page scripts no cross-browser way to read the computed tree, and test drivers read it through the
    DevTools protocol or WebDriver BiDi. Declared semantics, emitted through the highest-precedence ARIA, make the
    browser's result equal by the specification.
- **Proof.**
  - **State:**
    - a message sequence replayed through `update` gives the same model on every run;
    - a code edit that renames a model field keeps the state rebuilt by replay;
    - `view` cannot write: a write through `&Model` is a compile-fail test.
  - **Platform-owned state:** the audit's list, with each item fixed or recorded as an exception.
  - **Semantics:** the ARIA-snapshot gate is green for every variant, with a negative control (a component whose
    declared name differs from its rendered one makes the gate red).
  - **Rule types:**
    - `Label`: a component that requires a label cannot be called without one (a compile-fail test);
    - `Href`: constructing one from `javascript:alert(1)` is refused, and a unit test lists the refused schemes.
  - **Colour:**
    - a spec reads the computed foreground over a custom light background and a custom dark one, and each meets
      WCAG AA contrast;
    - a non-colour token value is rejected.
  - **Size:** the budget gate is red when the reference grows past its budget.
- **Residue** (only at boundaries we do not control).
  - The Elm style of the prelude differs from idiomatic Dioxus signals.
  - Messages that no longer parse after a code edit drop out of the replay.
  - A long log needs a snapshot plus its tail.
  - Engine support for `contrast-color()`.
  - Text over an image relies on the scrim token.
  - The accessible-name specification and assistive technology decide the rest of accessibility.
