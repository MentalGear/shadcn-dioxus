---
id: 551
title: "Drafting user- and LLM-generated UI: the draft is rsx, interpreted against a generated registry; its logic is pure Rust compiled in the browser"
status: "APPROVED 2026-12-01, after the ports. It is a product addition on top of the library, recorded as a…"
size: "L (inferred), in four steps after the…"
area: tooling
updated: 2026-12-01
---

# Row 551: Drafting user- and LLM-generated UI

## Item

A drafting mechanism for UI that a user or an LLM writes, on top of the library. A draft composes our real components
with custom logic, renders in milliseconds as it is edited, and can be kept as ordinary code. The example: a Lightbox
over the photo wall whose slides swipe up to add the photo to an album and down to delete it (rows
[548](./548-public-gesture-primitive-an-axis-with-snap-points.md) and
[549](./549-public-view-transition-primitive.md) supply the swipe and the re-layout).

The owner's words (2026-12-01): "I was thinking about adding it as a drafting mechanism for user or llm generated UI";
"Evaluate your recommended JS approach to compiling rust in browser (like https://github.com/AngelOnFira/weblings or
bettr)"; "are you sure this is the peak solution-by-construction?"; and "Very well, file all properly. But also add to
the row that when it is opened, but before the work is started, to check for the upcoming dioxus release if it might
change anything to the plan."

## Status / trigger

APPROVED 2026-12-01, after the ports. It is a product addition on top of the library, recorded as a scope decision in
[`decisions.md`](../decisions.md).

**When the row is opened, before any work starts:** check the upcoming Dioxus release (the next release after the
version in the workspace's `Cargo.toml`) against this plan. Read its release notes or changelog, its roadmap, and the
open work in its repository. Write the findings into this row with sources and dates, and change the plan where they
reach it. The points to look for:

- the `rsx` parser (`dioxus-rsx`) and how hot reload applies edits without compiling: an interpreter or template API
  could replace step 2;
- hot-patching (subsecond) running in the browser;
- exporting components as Web Components;
- procedural macros or wasm-bindgen changes that would make compiling the whole app in the browser possible;
- changes to the component or Props model that the registry is generated from.

## Size

L (inferred), in four steps after the two spikes in Detail.

## Detail

- **Why this construction** (evaluated 2026-12-01).
  - **Compiling the whole app in the browser is out of reach.**
    - Procedural macros: every `rsx!` and `#[component]` is a procedural macro, and no `rustc` built for WebAssembly
      runs them. The upstream work on WebAssembly procedural macros
      ([rust-lang/rust#157709](https://github.com/rust-lang/rust/pull/157709), a draft) targets a native `rustc`.
    - Size: the compiled WebAssembly libraries the preview links (195 files) were 323 MB raw and 86 MB gzipped on this
      round's release build; `dioxus_primitives` alone was 117 MB. That was an LLVM build; a Cranelift one would be
      smaller, unmeasured. The site's finished `.wasm` was 21 MB raw and 5.6 MB gzipped.
    - wasm-bindgen's post-link step would have to run in the browser as well.
  - **A std-only module does fit.** [Weblings](https://github.com/AngelOnFira/weblings) compiles one in the browser.
    The owner reports its playground is about 7 MB and that a hello world compiles in milliseconds to seconds.
  - **So the two halves get different engines.** The structure is interpreted and the logic is compiled. A separate
    JSON tree was rejected: it is a second language, needs code generation to keep a draft, and leaves a round-trip
    residue.
- **The construction, in order.**
  1. **The registry.** It is generated from the components' Props structs and manifests:
     - each component's name, props with their types, parts, slots and actions;
     - the docs, the interpreter, the validation and an LLM's component catalogue all read it;
     - see row [542](./542-one-generated-item-table-read-by-the-gates.md) (one generated item table) for the shared
       source.
  2. **The draft is `rsx`, interpreted.** It is parsed in the browser by `dioxus-rsx`, which the workspace already
     depends on. Component names and props resolve through the registry, and our real components render, so the
     shared state between compound parts, keyboard support, accessibility and the bridge all hold. Structure edits
     render in milliseconds. Dioxus's own hot reload works on the same split.
  3. **State is a typed model declared in the draft.** The braces in `rsx` bind to model paths and action names, and
     the interpreter evaluates them.
  4. **The logic is pure Rust over the model.** For example, `fn triage(m: &mut Model, item: usize, act: Act)`. It is
     compiled in a Web Worker against std only, and it follows row
     [509](./509-rust-decision-contract.md)'s decision contract: the draft's logic is the user's own decision kernel.
     - **Isolation:** its WebAssembly instance imports only the model interface, with no page, DOM or network. That
       is safer than JS handlers for LLM-written code.
     - **The compiler is swappable:** the interface is a plain WebAssembly module, so Weblings, a server-side build, or
       a future official `rustc` for WebAssembly are all backends.
  5. **Keeping a draft is wiring.** The `rsx` and the logic functions are already real Rust. Keeping a draft only
     generates the glue that turns the model into signals, and the result goes through the gates like any other code.
- **Validation an LLM can act on.** The interpreter's registry errors (for example, "`Gesture.snaps[2]`: an action snap
  needs a label") and `rustc`'s diagnostics are returned in a form an LLM can use to fix its own draft. A user's editor
  shows them inline.
- **The spikes, first.** If either fails, the row records the numbers and falls back to a fixed set of declarative
  actions (set, toggle, add to a list, remove from a list, move between lists, toast with undo) in place of compiled
  logic.
  - Weblings compiles a 200-line std-only logic module in a Worker. Measure the download and the cold and warm compile
    times.
  - The `rsx` interpreter renders the triage example from source text.
- **Proof.**
  - The triage example runs as a draft and as a kept crate, with the same per-frame behaviour in both.
  - The interpreter rejects a draft that breaks the registry, with an exact message.
  - The logic instance cannot reach the page: its import list holds the model interface only.
  - A kept draft passes every gate.
  - If row 548 or row 549 replaces an existing animation in the example, that move needs the owner's A/B approval.
- **Residue.**
  - The logic has no procedural macros (no `#[derive]`), though `macro_rules!` macros work. It can use std, plus only
    small pure crates precompiled for the same compiler.
  - The logic reaches the page only through the model and its actions.
  - Arbitrary Rust inside `rsx` braces waits until the draft is kept.
  - How long the in-browser compilers stay maintained is a risk, limited by the swappable backend. Weblings had 13
    commits and none after July 2026 when checked on 2026-12-01.
