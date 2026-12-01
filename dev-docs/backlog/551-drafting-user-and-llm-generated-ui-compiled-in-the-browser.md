---
id: 551
title: "Drafting user- and LLM-generated UI: a draft is an ordinary Dioxus crate on the prelude, compiled by the real rustc in the browser, loaded lazily"
status: "APPROVED 2026-12-01. It is a product addition on top of the library, recorded as a scope decision…"
size: "L (inferred)."
area: tooling
updated: 2026-12-01
---

# Row 551: Drafting user- and LLM-generated UI

## Item

A drafting mechanism for UI that a user or an LLM writes. A draft composes our real components with custom logic,
shows each edit while it is being made, and is kept as the file itself. The example: a Lightbox over the photo wall
whose slides swipe up to add the photo to an album and down to delete it. Rows
[548](./548-public-gesture-primitive-an-axis-with-snap-points.md) (the gesture primitive) and
[549](./549-public-view-transition-primitive.md) (the view-transition primitive) supply the swipe and the re-layout.

**Drafting is not a mode of the library.** It is the library's ordinary authoring loop hosted in the browser:
- the prelude (row [554](./554-the-prelude-one-model-changed-only-by-update-and-its-message-log.md)), on components that copy no platform-owned state and declare their semantics
  (row [552](./552-components-copy-no-platform-state-declared-semantics-rule-types-colour-contract.md));
- the docs (row [553](./553-docs-output-one-composer-html-markdown-and-llms-txt.md));
- the test harness;
- check, then test, then render.

The whole design, its map and its sources: [`drafting-ui-one-owner-per-fact-2026-12-01.md`](../research/drafting-ui-one-owner-per-fact-2026-12-01.md). This row is only the host. It applies the principle in [`decisions.md`](../decisions.md): every fact has exactly one
owner, the party that cannot be wrong about it.

1. **A draft is an ordinary Dioxus crate on the prelude.** Its `rsx`, its model, its `update` and its `view` are plain
   Rust, and keeping a draft means keeping the file. Its own `Cargo.toml` records the library version, and a renamed
   prop reaches it through row 552's `#[deprecated]` aliases, which `rustfix` migrates.
2. **The real `rustc` runs in the browser, loaded lazily.**
   - **What needs no toolchain:** viewing a draft needs only its compiled `.wasm`. Editing its structure (text, static
     attributes, element structure) takes the path Dioxus's own playground takes (Detail): the editor runs
     `dioxus_rsx_hotreload::diff_rsx` in the browser and posts the resulting `HotReloadMsg` as JSON into the draft's
     iframe, where `dioxus-web`'s built-in `playground` listener applies it through `dioxus_devtools::apply_changes`.
     No receiver of our own exists. An edit `diff_rsx` cannot apply (it returns `None`) recompiles.
   - **What downloads, and when:** the toolchain downloads on the first edit that changes logic. That is about 7 MB of
     `rustc` compiled to WebAssembly (Weblings-style), plus 36 MB of metadata to check and 52 MB of libraries to
     build, gzipped (measured below), cached once.
   - **It runs in a long-lived Worker,** which keeps the metadata and `rustc`'s incremental state between rounds, the
     way a language server stays warm.
   - **`rustc` is the only checker.** Its error codes, spans and suggestions are what a user or an LLM repairs a draft
     from.
3. **Dioxus's macros run inside that `rustc`, through its own procedural-macro bridge.** `rsx!`, `#[component]` and
   `#[derive(Props)]` (from `dioxus-core-macro` in 0.7 and `dioxus-vdom-macro` from 0.8), and the derives the prelude's
   model needs, are linked statically into the browser `rustc`'s
   macro loader, or loaded as WebAssembly modules once `rustc` supports that. Spans are the real ones, so an error
   points into the draft's own `rsx`.
4. **The capability policy.** The prelude is the same crate every user imports; the restriction is only in what the
   host passes to `rustc`.
   - `rustc` is given only the prelude and `std`, so the prelude's export list is the draft's complete list of
     capabilities. On `wasm32-unknown-unknown`, `std` has no file system and no network.
   - The draft runs in a sandboxed iframe on an opaque origin.
   - `#![forbid(unsafe_code)]` rules out raw WebAssembly imports.
   - A heartbeat from the editor replaces a draft that never returns, such as an endless loop, and reports it as a
     diagnostic. That holds where the browser runs the sandboxed iframe in its own process (Residue).
5. **The feedback pipeline.** Stages run cheapest first and only the first failing one reports, errors before
   warnings.
   1. A check, without building.
   2. The draft's message-sequence tests, headless, through row 554's test harness.
   3. A render at phone and laptop widths, with overflow reported.

   `rustfix` applies `rustc`'s suggestions.
6. **Across a code edit, the user notices nothing they own.**
   - The host replays the message log through the new `update` (row 554), so the model survives fields that change
     shape.
   - It refocuses the element with the same declared identity (role and `Label`) and restores each identified scroll
     container's position. The platform owns focus and scroll; the host only re-applies them.
   - An animation in progress restarts.
7. **Agents operate a draft the way a user does:** they find elements by the declared identities and act through the
   UI or through messages. The message log records what they did.
8. **Streaming arrives in whole Rust items.** An item is complete once its closing brace arrives, so an LLM's draft
   is shown item by item. A component that has not arrived yet renders as a placeholder, and errors are held until
   the stream ends (OpenUI Lang's rule). No tolerant parser is needed.
9. **The reference for users and LLMs is the library's documentation** (row 553): the HTML and Markdown pages,
   `llms.txt`, and the prelude's reference within its size budget. There is no separate catalogue.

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
- On the design summary: "very well, make sure all is documented properly. also the check again with latest dioxus in
  development to ensure when the relevant rows for this design builds, it is in line with what comes".

## Status / trigger

APPROVED 2026-12-01. It is a product addition on top of the library, recorded as a scope decision in
[`decisions.md`](../decisions.md). It comes after the ports and after rows 552 and 554; row 553 comes before the ports.

**When the row opens, before any work, in this order:**

1. **The Dioxus check.** Repeat the check of 2026-12-01 (below) against the then-current Dioxus: its release notes or
   changelog, its roadmap, its main branch and its open work. Write the findings into this row with sources and
   dates, and change the plan where they reach it. Rows 552, 553 and 554 do the same when they open. Look for:
   - hot reload and hot-patching (subsecond) in the browser;
   - the split of `dioxus-core-macro` into libraries;
   - changes to procedural macros or wasm-bindgen's post-link step;
   - Web Components;
   - the component, Props and Store model;
   - accessibility in Dioxus or Blitz;
   - official LLM tooling or an in-browser playground.

   Also check `rustc`'s WebAssembly procedural macros
   ([rust-lang/rust#157709](https://github.com/rust-lang/rust/pull/157709), a draft on 2026-12-01) and the state of the
   in-browser `rustc` projects.
2. **The spikes.** Choose the ones still relevant after step 1 (owner 2026-12-01: "set the spikes when relevant when
   the row opens, not now"). None runs before the row opens. The candidates are under Detail.

## Size

L (inferred).

## Detail

- **Dioxus in development, checked 2026-12-01** (a sub-agent, through summaries of GitHub and the Dioxus site; PR numbers
  as relayed). Row [525](./525-dioxus-0-8-readiness-ledger.md), the 0.8 readiness ledger, holds the items for the whole
  repository.
  - **Releases.** The latest stable is 0.7.11 (2026-11-27, a CLI-only patch). The latest pre-release is
    0.8.0-alpha.4 (2026-11-27), which `main` carries. No date for a stable 0.8 is stated. The 0.8 roadmap
    (https://github.com/DioxusLabs/dioxus/discussions/5024) has "no plans to drastically change state management or
    fullstack".
  - **The macro crate is renamed in 0.8.** `dioxus-core-macro` becomes `dioxus-vdom-macro` (alpha.4, #6021 and #6024),
    and `dioxus-core` becomes `dioxus-vdom` behind a new `dioxus-core` facade; the `dioxus::core` paths stay.
    `#[component]` and `#[derive(Props)]` stay inside the macro crate, with no stated plan to split them out. Item 3's
    static link names the macro crate of the Dioxus version the row builds on.
  - **`rsx!` expands to a const builder API that can be used directly, with trait-based elements and
    `define_elements!`** (alpha.2, #5554). To evaluate when the row opens, as inference: the builder could carry
    structure edits as data without the macro, and row 552's declared semantics could render through typed elements.
  - **Hot reload in `dx serve` is driven by the `dx` CLI,** but the diffing crate (`dioxus-rsx-hotreload`, pure `syn`
    and `quote`) and the receiver (`dioxus-devtools`, optional in `dioxus-web` from alpha.4, #6028) are separate
    crates, and an in-browser path exists: Dioxus's own playground (below).
  - **Dioxus's playground does in-browser structure edits** (read 2026-12-01 in `DioxusLabs/docsite`,
    https://github.com/DioxusLabs/docsite/tree/main/packages/playground; the old `DioxusLabs/playground` repository is
    archived and points there).
    - Its browser component (`dioxus-playground`) depends on `dioxus-rsx-hotreload`, `dioxus-devtools`,
      `dioxus-autofmt` and `dioxus-rsx-rosetta`. Its `src/hotreload.rs` calls `diff_rsx` in the page and posts the
      JSON `HotReloadMsg` to the preview iframe (`iframeElem.contentWindow.postMessage(hrMsgJson, "*")`). An edit it
      cannot apply falls back to a full rebuild (`NeedsRebuild`).
    - `dioxus-web` 0.7.9 has the matching listener: `playground()` in `src/devtools.rs` takes each window `message`
      event, parses it as a `HotReloadMsg`, and the run loop applies it with `dioxus_devtools::apply_changes`.
    - Verified locally: `dioxus-rsx-hotreload` 0.7.9 builds for `wasm32-unknown-unknown` on the workspace's
      toolchain (a scratch probe, not committed). Its API is `diff_rsx(new: &syn::File, old: &syn::File) ->
      Option<Vec<ChangedRsx>>`, with `None` meaning a rebuild, and `HotReloadResult::new`. `apply_changes(dom, msg)`
      is public on every target; only the WebSocket `connect` is native-only.
    - The playground compiles on a server: an axum service runs `dx build --platform web` per snippet and serves the
      `.wasm` and `.js` from a temporary URL. No size or latency figure is stated, and the live playground could not be
      reached from this session.
    - **What this row takes from it:**
      - its structure-edit path, as item 2 says;
      - `dioxus-autofmt`, to format a draft's `rsx`;
      - `dioxus-rsx-rosetta`, to turn pasted HTML into `rsx`;
      - its server build, as spike 1's fallback.
    - **To watch:**
      - the listener checks no message origin, which is harmless inside the sandbox;
      - it is compiled only into debug builds with the `devtools` feature, which edit mode uses;
      - a message's `for_build_id` must match the draft's build, so the host sets it.
  - **Subsecond hot-patching runs on wasm only under `dx`** (alpha.2, #5843), so this row does not rely on it.
  - **No official LLM tooling:** `dioxuslabs.com/llms.txt` is not found, and only a community MCP server exists. Row
    553's `llms.txt` is ours.
  - **The edition is 2024** from 0.8.0-alpha.0.
  - **Not verified:** the Stores API on `main`, and the comments of the roadmap discussion.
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
  - For comparison, the preview's whole graph is 323 MB raw and 86 MB gzipped of libraries, and the site's finished
    `.wasm` is 21 MB raw and 5.6 MB gzipped.
  - The owner reports that Weblings' playground is about 7 MB, and that a hello world compiles in milliseconds to
    seconds.
- **How this construction was reached.** Each version was taken apart until every remaining cause was a platform limit
  or a deliberate choice.
  - **A JSON tree:** a second language that needs code generation to keep a draft.
  - **An `rsx` interpreter with a reflected registry:** its checker reimplemented Rust's rules for prop values.
  - **`FromDraft` conversions with a `model!` macro:** still an interpreter, a second description of the model, and a
    parity gate.
  - **Pre-expanding `rsx!` outside `rustc`:** it needs a span map, which the macro bridge makes unnecessary.
  - **A facade crate only for drafts:** it became the library's own prelude, because everything a draft needs (a narrow
    vocabulary, a test harness, a size budget) is what every user needs.
  - **An LLM evaluation:** dropped once there was one mode; the fix corpus and deterministic tests are the proof.
- **Lessons from Declare** (2026-12-01).
  - **Sources:**
    - the article (https://davidtemkin.github.io/declarelang/), read in full;
    - its skill file (https://raw.githubusercontent.com/davidtemkin/declarelang/main/skill/SKILL.md);
    - its Hacker News thread (https://news.ycombinator.com/item?id=50622854), read through summaries of about 60 of 98
      comments.

    The article's evaluations are single runs, and its language reference returned an error. Each lesson was taken
    apart to its root, and this is where each ended:
  - **Diagnostics with a code, a span and a fix:** `rustc`'s own errors and suggestions, applied by `rustfix`.
  - **A verification ladder:** the feedback pipeline, with `rustc` as its one static check.
  - **Reads that cannot be followed are errors:** name resolution in `rustc`.
  - **Handlers without page access:** the capability policy.
  - **Version stamps:** the draft's `Cargo.toml` and row 552's deprecations.
  - **A drift check against hand-built overlays:** row 554's prelude offers no hand-built measuring or focus.
  - **A help command:** `rustc --explain`, and a lookup over the prelude's reference (row 553).
  - **A language reference for LLMs:** row 553's output, within row 554's size budget.
  - **Typed URLs, required labels, contrast:** row 552's `Href`, `Label` and colour contract.
  - **The thread's objection that models lack training data for a new language:** it does not apply, because a draft
    is `rsx` and Rust.
- **Compared with Slint** (2026-12-01, independently, by a sub-agent).
  - **Slint owns its language,** so one front end serves as checker, interpreter, code generator and language server.
    SlintPad previews every keystroke from one module measured at 4.7 MB gzipped, and keeps the app's state across
    reloads.
  - **Slint's web target renders into a `<canvas>`,** and its docs say "Accessibility features (such as screen readers)
    are not available" and that it "is currently not recommended for building general-purpose web applications"
    (https://docs.slint.dev/latest/docs/slint/guide/platforms/web/).
  - **SlintPad runs no Rust logic,** so it cannot run a draft such as the triage example.
  - **Slint's royalty-free licence forbids apps that expose "the Software's APIs"** (https://slint.dev/terms-and-conditions).
  - **What was taken from it, each at its root:**
    - accessibility identity for tests and agents became row 552's declared semantics;
    - its purity rules became row 554's single model changed only by `update`;
    - its state across reloads became the message log;
    - its small footprint became this row's lazy toolchain;
    - its Markdown docs and `llms.txt` became row 553.
  - **The verdict:** the DOM foundation is right for a web component library.
- **Other projects read** (2026-12-01):
  - A2UI Express (https://developers.googleblog.com/fast-reliable-a2ui/): a prompt and a compiler from one schema. Our
    prelude and its reference already work this way.
  - OpenUI Lang (https://www.openui.com/docs/openui-lang/specification): errors held until a stream ends, taken for
    streaming.
  - Slab (https://github.com/stencil-hq/slab): golden-output tests, which our Playwright specs already cover.
  - Exact (https://github.com/expo/exact): one command surface for agents, which agrees with item 7.
- **Candidate spikes, chosen when the row opens.** Each has a fallback, and the draft's format is the same crate under
  every fallback.
  1. **The browser toolchain builds and links a small Dioxus web app on the prelude.** That needs a matching `rustc`
     version, a linker for a multi-MB output, and wasm-bindgen's post-link step in the browser.
     - Fallback: a build server in the manner of Dioxus's playground (`dx build --platform web` per draft, the output
       served from a temporary URL). It reimplements nothing, but it needs hosting that GitHub Pages cannot give, so
       choosing it is the owner's call when the row opens. The interpreter construction of 2026-12-01 is no longer a
       fallback: it reimplements Rust's rules for prop values.
  2. **Dioxus's macros run inside the browser `rustc` through the macro bridge,** statically linked.
     - Fallback: pre-expansion with the same libraries and a span map.
  3. **The playground's structure-edit path in our sandboxed iframe.** The path itself is shown by Dioxus's
     playground. Measure the share of edits it applies and the time per code edit.
     - Fallback: every edit recompiles, with the message log replayed.
  4. **The real download,** rebuilt with the browser toolchain.
  5. **Process isolation of a sandboxed iframe per engine,** for the heartbeat.
- **Proof.**
  - The triage example is drafted and kept, with the same per-frame behaviour as a draft and as a kept crate.
  - **The fix corpus:** for each broken draft in it, applying `rustc`'s suggestions with `rustfix` yields a draft that
    compiles.
  - A draft that names anything outside the prelude fails to compile, and the sandboxed iframe reaches no other origin.
  - A code edit keeps the model (by replay), the focused element and the scroll positions.
  - A streamed draft shows each completed item, and no error appears before the stream ends.
  - A kept draft passes every gate.
  - Moving an existing animation in the example onto row 548's or row 549's primitive needs the owner's A/B approval.
- **Residue** (only at boundaries we do not control).
  - The download on the first edit that changes logic (about 60 MB once, inferred from the measured 52 MB plus the
    toolchain).
  - The compiler-version lock between the browser `rustc` and the prelude's build.
  - A maintained patch to the browser `rustc`'s macro loader, until `rustc` loads WebAssembly macros itself.
  - Which edits Dioxus's hot reload can apply.
  - An endless loop can freeze the editor where the browser does not give the sandboxed iframe its own process.
  - Rust's grammar decides the streaming unit.
  - How long the in-browser `rustc` projects stay maintained. Weblings had 13 commits and none after July 2026 when
    checked on 2026-12-01; the toolchain is a swappable backend.
