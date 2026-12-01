---
id: 554
title: "The prelude: one model changed only by update, its message log, a headless test harness, fully documented within a size budget"
status: "APPROVED 2026-12-01, split from row 552. It is a new module with its own files and touches no code…"
size: "L (inferred)."
area: primitives
updated: 2026-12-01
---

# Row 554: The prelude

## Item

`dioxus_primitives::prelude` is the library's recommended authoring surface, for every user. A draft written by a
user or an LLM (row [551](./551-drafting-user-and-llm-generated-ui-compiled-in-the-browser.md)) compiles against it
and nothing else; a hand-written app imports it like any other module, and the full API stays reachable through
explicit paths. The whole design, its map and its sources:
[`drafting-ui-one-owner-per-fact-2026-12-01.md`](../research/drafting-ui-one-owner-per-fact-2026-12-01.md). It builds
on row [552](./552-components-copy-no-platform-state-declared-semantics-rule-types-colour-contract.md): components that
copy no platform-owned state, declared semantics and the rule types.

1. **App state is one model, changed only by `update`** (the Elm architecture, with an event log).
   - **Writes.** `update(&mut Model, Msg)` is the only place a write happens, and `view(&Model)` can only read. Purity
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
2. **The test harness** drives a headless `VirtualDom` through row 552's declared identities and through messages.
   Tests of a draft and of an app are the same kind of test.
3. **The prelude stays small and fully documented.**
   - `#![deny(missing_docs)]` on the prelude, so `rustc` requires a doc comment on every export (`primitives` only
     warns today).
   - **A size budget,** a ratchet gate in the manner of `check-js-volume`: the prelude's generated reference (row
     [553](./553-docs-output-one-composer-html-markdown-and-llms-txt.md)'s output) must fit in an LLM's context in full,
     so an LLM never needs to guess a name. For scale, Declare's whole language reference is about 21k tokens.
   - The prelude offers no hand-built measuring or focus, so an overlay can only come from our components.

The owner's words (2026-12-01): "very well, make sure all is documented properly", and on the order: "should our new
design be placed before the ports?", then "approved".

## Status / trigger

APPROVED 2026-12-01, split from row 552. It is a new module with its own files and touches no code the ports own, so
it runs as a lane alongside the ports. It comes after row 552 (the harness reads its declared identities) and before
row 551. When the row opens, repeat the Dioxus check of row 551 against the then-current Dioxus first: Stores, signals
and the timers.

## Size

L (inferred).

## Detail

- **Dioxus in development, checked 2026-12-01** (the full findings are in row 551's Detail and row
  [525](./525-dioxus-0-8-readiness-ledger.md)).
  - **State.** Stores are a crate on `main` (`dioxus-stores`), and the 0.8 roadmap has "no plans to drastically change
    state management", so a model on Stores is built on stable ground. No official Elm-style API exists to collide
    with.
  - **Timers.** `dioxus-timers` arrives in 0.8.0-alpha.4 (`use_interval`, `use_timeout`, `use_debounce`, `sleep`;
    #6162). The prelude's timer commands are built on it once the library is on 0.8.
- **How this construction was reached** (2026-12-01).
  - **Separate capability types for reads and writes** were replaced by Rust's own borrows: the Elm architecture makes
    `&` versus `&mut` the capability.
  - **The residue of the capability split** was five problems, and the single model with its message log removes all
    five:
    - effects that write;
    - stale reads through copied values;
    - borrow errors in signal code;
    - component-internal state lost on reload;
    - fields that change shape.
  - **A facade crate only for drafts** became this prelude: what a draft needs (a narrow vocabulary, a test harness, a
    size budget) is what every user needs.
- **Proof.**
  - A message sequence replayed through `update` gives the same model on every run.
  - A code edit that renames a model field keeps the state rebuilt by replay.
  - `view` cannot write: a write through `&Model` is a compile-fail test.
  - The budget gate is red when the reference grows past its budget.
  - An undocumented export fails to compile.
- **Residue** (only at boundaries we do not control).
  - The Elm style of the prelude differs from idiomatic Dioxus signals.
  - Messages that no longer parse after a code edit drop out of the replay.
  - A long log needs a snapshot plus its tail.
