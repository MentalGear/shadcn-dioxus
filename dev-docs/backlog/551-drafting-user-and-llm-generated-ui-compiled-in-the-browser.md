---
id: 551
title: "Drafting user- and LLM-generated UI: a draft is an ordinary Dioxus crate, compiled by the real rustc in the browser in edit mode"
status: "APPROVED 2026-12-01. It is a product addition on top of the library, recorded as a scope decision…"
size: "L (inferred)."
area: tooling
updated: 2026-12-01
---

# Row 551: Drafting user- and LLM-generated UI

## Item

A drafting mechanism for UI that a user or an LLM writes, on top of the library. A draft composes our real
components with custom logic, shows each edit while it is being made, and is kept as the file itself. The example: a
Lightbox over the photo wall whose slides swipe up to add the photo to an album and down to delete it. Rows
[548](./548-public-gesture-primitive-an-axis-with-snap-points.md) (the gesture primitive) and
[549](./549-public-view-transition-primitive.md) (the view-transition primitive) supply the swipe and the re-layout.

**The construction:**

- **A draft is one ordinary Dioxus crate.** Its `rsx`, its components and its logic are plain Rust, and keeping a draft
  means keeping the file.
- **Edit mode carries the real `rustc`, compiled to WebAssembly** (Weblings-style). A one-time, cached download checks
  and compiles the draft against `draft_prelude`, the library half's facade crate (row
  [552](./552-draftable-library-rule-types-colour-contract-and-the-draft-prelude.md)).
  - `rustc` is the only checker. Its error codes, spans and suggestions are what a user or an LLM repairs a draft
    from, and `rustfix` applies the suggestions.
  - Viewing a draft needs only its finished `.wasm`, not the toolchain.
- **The macros run inside that `rustc`, through its own procedural-macro bridge.** `rsx!`, `#[component]` and
  `#[derive(Props)]` come from `dioxus-core-macro`, which is linked statically into the browser `rustc`'s macro
  loader, or loaded as a WebAssembly module once `rustc` supports that. Spans are the real ones, so an error points
  into the draft's own `rsx`; no span map and no second expansion exist.
- **Structure edits take Dioxus's own hot-reload path.** As in `dx serve`, the `rsx` is diffed and templates are sent
  to the running draft; the receiver, `dioxus-devtools`, is already in our lockfile. The compiler runs only for edits
  that change code.
- **Isolation by construction.**
  - The draft runs in a sandboxed iframe on an opaque origin.
  - `rustc` resolves names only from `draft_prelude` and `std`. On `wasm32-unknown-unknown`, `std` has no file system
    and no network.
  - `#![forbid(unsafe_code)]` rules out raw WebAssembly imports.
  - A draft that never returns, such as an endless loop, is caught by a heartbeat from the editor, which replaces the
    unresponsive iframe and reports it as a diagnostic. That holds only where the browser runs the sandboxed iframe
    in its own process; confirm per engine when the row opens (Residue).
- **Versions.** A draft is a crate, so its own `Cargo.toml` records the library version. A renamed prop reaches it
  through row 552's `#[deprecated]` aliases, which `rustfix` migrates.
- **The reference for users and LLMs is the library's own documentation.** That is each component's `docs.md` and its
  `variants/` (already compiled by the build), and the rustdoc of `draft_prelude`. There is no separate catalogue.

The owner's words (2026-12-01), in order:

- "I was thinking about adding it as a drafting mechanism for user or llm generated UI".
- "Evaluate your recommended JS approach to compiling rust in browser (like https://github.com/AngelOnFira/weblings or
  bettr)".
- "are you sure this is the peak solution-by-construction?", then "Evaluate again if it can be further deconstructed".
- On the measured download: "If a user wants to edit, they might be ok to load more data in edit mode. for the macro,
  are there no elegant solutions?"
- "Very well, file all properly. But also add to the row that when it is opened, but before the work is started, to
  check for the upcoming dioxus release if it might change anything to the plan."
- "I approve, make sure all is properly documented. Also set the spikes when relevant when the row opens, not now."

## Status / trigger

APPROVED 2026-12-01. It is a product addition on top of the library, recorded as a scope decision in
[`decisions.md`](../decisions.md). It comes after the ports and after row 552, the library half it compiles against.

**When the row opens, before any work, in this order:**

1. **The Dioxus release check.** Check the next Dioxus release after the version in the workspace's `Cargo.toml`
   against this plan: read its release notes or changelog, its roadmap and the open work in its repository. Write the
   findings into this row with sources and dates, and change the plan where they reach it. Look for:
   - hot reload and hot-patching (subsecond) running in the browser;
   - the split of `dioxus-core-macro` into libraries, as `dioxus-rsx` is today;
   - changes to procedural macros or to wasm-bindgen's post-link step;
   - exporting components as Web Components;
   - changes to the component and Props model.

   Also check `rustc`'s WebAssembly procedural macros
   ([rust-lang/rust#157709](https://github.com/rust-lang/rust/pull/157709), a draft on 2026-12-01) and the state of the
   in-browser `rustc` projects.
2. **The spikes.** Choose the ones that are still relevant after step 1 (owner 2026-12-01: "set the spikes when
   relevant when the row opens, not now"). None runs before the row opens. The candidates are under Detail.

## Size

L (inferred).

## Detail

- **Evidence, measured or verified 2026-12-01.**
  - `rsx!` in `dioxus-core-macro` 0.7.9 is `syn::parse::<dioxus_rsx::CallBody>` followed by `into_token_stream`.
    `#[component]` and `#[derive(Props)]` are about 2,600 lines in the same crate, written on `syn`, `quote` and
    `proc-macro2`.
  - `dioxus-rsx` builds for `wasm32-unknown-unknown` on the workspace's toolchain (1.97). The probe module has no
    imports, expands a nested component call in 16 ms including instantiation, and is 1.8 MB, or 400 KB gzipped (a
    scratch probe, not committed).
  - The compiled data for the 95 crates of `dioxus-primitives`'s wasm graph found in this round's release build:
    - metadata (enough to type-check): 109 MB raw, 36 MB gzipped;
    - full libraries (enough to compile and link): 216 MB raw, 52 MB gzipped.

    That was an LLVM build, which would be rebuilt with the browser toolchain's exact `rustc`.
  - For comparison, the preview's whole graph: 323 MB raw and 86 MB gzipped of libraries. The site's finished `.wasm`:
    21 MB raw, 5.6 MB gzipped.
  - The owner reports that Weblings' playground is about 7 MB, and that a hello world compiles in milliseconds to
    seconds.
- **How this construction was reached.** Each earlier version was taken apart until every remaining cause was a
  platform limit or a deliberate choice.
  - **A JSON tree** was rejected: a second language that needs code generation to keep a draft.
  - **An `rsx` interpreter with a reflected registry** was rejected: its checker reimplemented Rust's rules for prop
    values.
  - **`FromDraft` conversions with a `model!` macro** were rejected: still an interpreter, a second model
    description, and a parity gate, with less expressiveness.
  - **Pre-expanding `rsx!` outside `rustc`** was rejected: it needs a span map back to the draft, which the macro bridge
    makes unnecessary.
  - **An LLM evaluation of two modes** was dropped once there was one mode. Its proof purpose is taken by the fix
    corpus below.
- **Lessons from Declare** (2026-12-01). The sources: the article, a declarative UI language for humans and AIs
  (https://davidtemkin.github.io/declarelang/), and its Hacker News thread
  (https://news.ycombinator.com/item?id=50622854), read in full and through summaries of about 60 of 98 comments. The
  article's evaluations are single runs. Each lesson was taken apart to its root, and this is where each ended:
  - **Diagnostics with a code, a span and a fix:** `rustc`'s own errors and suggestions, applied by `rustfix`.
  - **A verification ladder:** `rustc` is the one static check, and the fix corpus is the proof.
  - **Reads that cannot be followed are errors, never silent fallbacks:** name resolution in `rustc`.
  - **Handlers without page access:** the `draft_prelude` facade and the sandboxed iframe.
  - **Version stamps:** the draft's `Cargo.toml` and row 552's deprecations.
  - **A language reference for LLMs:** the library's own docs and compiled `variants/`.
  - **Typed URLs and required labels:** row 552's `Href` and `Label`.
  - **Contrast:** row 552's colour contract.
  - **The thread's objection that models have no training data for a new language:** it does not apply, because a draft
    is `rsx` and Rust.
- **Candidate spikes, chosen when the row opens.** Each has a fallback, and the draft's format is the same `rsx` crate
  under every fallback.
  1. **The browser toolchain builds and links a small Dioxus web app against `draft_prelude`.** That needs a matching
     `rustc` version, a linker for a multi-MB output, and wasm-bindgen's post-link step in the browser.
     - Fallback: the interpreter construction of 2026-12-01 (`FromDraft` conversions, the `model!` macro, a parity gate
       against the compiled `variants/`), as a separate engine.
  2. **`dioxus-core-macro` runs inside the browser `rustc` through the macro bridge,** statically linked.
     - Fallback: pre-expansion with the same libraries and a span map.
  3. **Dioxus's hot-reload diffing builds for and runs in the browser,** and the time per code edit.
     - Fallback: every edit recompiles, with the model's state serialised across reloads.
  4. **The real download,** rebuilt with the browser toolchain.
- **Proof.**
  - The triage example is drafted and kept, with the same per-frame behaviour as a draft and as a kept crate.
  - **The fix corpus:** for each broken draft in it, applying `rustc`'s suggestions with `rustfix` yields a draft that
    compiles.
  - A draft that names anything outside `draft_prelude` fails to compile, and the sandboxed iframe reaches no other
    origin.
  - A kept draft passes every gate.
  - Moving an existing animation in the example onto row 548's or row 549's primitive needs the owner's A/B approval.
- **Residue.**
  - The edit-mode download (about 60 MB once, inferred from the measured 52 MB plus the toolchain).
  - The compiler-version lock between the browser `rustc` and the `draft_prelude` build.
  - A maintained patch to the browser `rustc`'s macro loader, until `rustc` loads WebAssembly macros itself.
  - A draft's app state is lost on a code edit unless the model is serialised across the reload.
  - An endless loop in a draft can freeze the editor where the browser does not give the sandboxed iframe its own
    process.
  - How long the in-browser `rustc` projects stay maintained. Weblings had 13 commits and none after July 2026 when
    checked on 2026-12-01; the toolchain is a swappable backend.
