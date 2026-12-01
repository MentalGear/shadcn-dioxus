# Drafting user- and LLM-generated UI: one owner per fact (2026-12-01)

The design the owner approved on 2026-12-01 ("very well, make sure all is documented properly"). It was reached in one
session by taking each candidate apart to its root until every remaining cause was a boundary this repository does not
control. It backs rows [551](../backlog/551-drafting-user-and-llm-generated-ui-compiled-in-the-browser.md) (the
browser host), [552](../backlog/552-components-copy-no-platform-state-declared-semantics-rule-types-colour-contract.md)
(components copy no platform-owned state, declared semantics, rule types, the colour contract),
[554](../backlog/554-the-prelude-one-model-changed-only-by-update-and-its-message-log.md) (the prelude), [553](../backlog/553-docs-output-one-composer-html-markdown-and-llms-txt.md) (the docs output) and step 4 of
[542](../backlog/542-one-generated-item-table-read-by-the-gates.md) (one scanner). The rows hold the work, the proof and
the residue; this note holds the whole picture. The owner's words are quoted in each row's Item, and the decisions in
[`decisions.md`](../decisions.md).

## The principle

**Every fact has exactly one owner, the party that cannot be wrong about it.**

- **The platform** owns what it computes: focus, hover, scroll, selection, input composition, layout, accessible names
  and animations.
- **The code** owns the API: types, `///` comments, compiled examples.
- **The model** owns app state.

Everything else is derived from the owner, or checked against it with the owner as the oracle. Types enforce each
owner's rules. A problem may remain only at a boundary the repository does not control.

The principle continues what the repository already records: the functional core and graph research of 2026-11-19
([`functional-core-and-graph-ssot-2026-11-19.md`](./functional-core-and-graph-ssot-2026-11-19.md)), row
[509](../backlog/509-rust-decision-contract.md)'s decision contract, and row 542's item table.

## The map: every feature up to where control ends

| Fact | Single owner | Derived from it | Where control ends |
|---|---|---|---|
| Component API: props, types, rules | the code: types, `///` comments, `Label`/`Href` | props tables, the prelude reference, `rustc`'s errors | `rustc` |
| Code inventory | row 542's item table | gates, the prelude export list, the site navigation, `llms.txt` | none |
| Docs prose | `docs.md` | HTML and Markdown from one composer | people writing it correctly |
| Examples | the compiled `variants/` | docs, the LLM reference | none |
| App state | the model, changed only by `update` | the view, persistence, undo, replay, tests | Dioxus's runtime |
| Transient UI state | the browser | nothing; identity restores focus and scroll after an edit | the browser |
| Accessibility semantics | the declared role, `Label` and states | ARIA, AccessKit, test and agent identity | the accessible-name specification and assistive technology; the browser is the oracle in CI |
| Colour and contrast | theme token pairs | the derived foreground in CSS | CSS engine support; image pixels |
| Layout | the browser | nothing; checked by rendering at two widths | the browser |
| Gestures (row 548) | the platform's pointer facts, decided by the kernel | CSS variables | OS edge gestures |
| Motion (row 549) | the browser's View Transitions | Rust only declares names and state changes | one transition per page |
| Draft capabilities | the prelude's export list, plus the host's policy | what `rustc` can name, the iframe sandbox | the browser's sandbox and process model |
| Macros | Dioxus's macro code, inside `rustc` | real spans and suggestions | `rustc`'s macro loader |
| Live edits | Dioxus's hot reload | template patches | which edits hot reload applies |
| Versions | Cargo plus `#[deprecated]` | `rustfix` migrations, log replay across edits | messages that no longer parse |
| Streaming | complete Rust items | the item-by-item preview | Rust's grammar |
| Download | the lazy toolchain | — | WebAssembly dynamic linking for Rust |

One violation was found while mapping: `check-props-docs` builds its own `props-scan` binary over the same code that
row 542's item table scans. Row 542's step 4 merges them.

## The design

- **Row 553, docs output, before the ports.**
  - One component list renders the site's navigation and `llms.txt`.
  - One composer renders each page as HTML and as Markdown, from:
    - the generated props table;
    - the `docs.md` prose;
    - the compiled `variants/`.
  - A gate requires every Rust block in a `docs.md` to be a compiled variant.
- **Row 552, the components, before the ports.**
  - **Platform-owned state is never copied,** with an audit of today's copies. The audit tells each port what to delete
    instead of porting it.
  - **Declared accessibility semantics,** emitted through the highest-precedence ARIA. A Playwright gate compares
    them with the browser's computed tree.
  - **The rule types** `Label` and `Href`, and renames as `#[deprecated]` aliases.
  - **The colour contract,** typed with `@property`, with a derived foreground and a scrim token.
- **Row 554, the prelude, for every user, as a lane alongside the ports.**
  - **State.** One model, changed only by `update(&mut Model, Msg)` and read by `view(&Model)`. Commands return
    asynchronous work as messages, and a host-owned message log gives persistence, undo, replay and deterministic
    tests. Rendering stays fine-grained through Stores.
  - **A test harness** that drives a headless `VirtualDom` through the declared identities and messages.
  - **Small and documented:** `#![deny(missing_docs)]`, and a size-budget gate so the whole reference fits in an LLM's
    context.
- **Row 551, the browser host, after the ports and after rows 552 and 554.**
  - A draft is an ordinary Dioxus crate on the prelude, and keeping it means keeping the file.
  - **The real `rustc` runs in the browser, loaded lazily.** Viewing and structure edits run without it. Structure
    edits take Dioxus's own playground path: `diff_rsx` in the editor, the JSON `HotReloadMsg` posted into the iframe,
    and `dioxus-web`'s built-in listener. The toolchain downloads on the first edit that changes logic and runs in a
    long-lived Worker. If the in-browser toolchain fails its spike, the fallback is a build server in the manner of
    the playground's.
  - **Dioxus's macros run inside that `rustc`** through its macro bridge.
  - **The capability policy:**
    - `rustc` is given the prelude and `std` only;
    - the draft runs in a sandboxed iframe on an opaque origin;
    - `#![forbid(unsafe_code)]`;
    - a heartbeat replaces a hung draft.
  - **The feedback pipeline:** a check, then message-sequence tests, then a render at two widths. Only the first
    failure reports, with errors before warnings, and `rustfix` applies the suggestions.
  - **A code edit** replays the log and restores focus and scroll by identity.
  - **Agents** operate a draft through the declared identities and messages.
  - **Streaming** arrives in whole Rust items, with errors held until the stream ends.
  - **When the row opens,** the Dioxus check comes first, then the spikes it leaves relevant.

## Evidence (measured or read 2026-12-01)

- `rsx!` in `dioxus-core-macro` 0.7.9 is `syn::parse::<dioxus_rsx::CallBody>` followed by `into_token_stream`.
  `dioxus-rsx` builds for `wasm32-unknown-unknown` on the workspace's toolchain (1.97). The probe has no imports,
  expands a nested component call in 16 ms, and is 400 KB gzipped.
- The compiled data for `dioxus-primitives`'s wasm graph (95 crates found):
  - metadata: 109 MB raw, 36 MB gzipped;
  - libraries: 216 MB raw, 52 MB gzipped.

  The preview's whole graph is 86 MB gzipped, and the site's `.wasm` 5.6 MB gzipped.
- Blitz's AccessKit tree (`blitz-dom` 0.2.4) is 78 lines that map tags to roles, with no ARIA and no names.
- Props tables are already generated from the code (`preview/build.rs`, `check-props-docs`).
- **Dioxus's playground** (`DioxusLabs/docsite`, `packages/playground`):
  - It runs `dioxus_rsx_hotreload::diff_rsx` in the browser and posts the JSON `HotReloadMsg` into its preview iframe.
  - `dioxus-web` 0.7.9 applies such messages through its built-in `playground` listener.
  - It compiles on an axum server with `dx build --platform web`.
  - `dioxus-rsx-hotreload` 0.7.9 builds for `wasm32-unknown-unknown` here (a scratch probe).
- **Dioxus in development:** 0.7.11 is stable, and `main` is at 0.8.0-alpha.4. The findings are in row 551's Detail,
  and the repository-wide items in row [525](../backlog/525-dioxus-0-8-readiness-ledger.md).

## Projects evaluated, and what each contributed

- **Weblings** (https://github.com/AngelOnFira/weblings): `rustc` compiled to WebAssembly; the backend of row 551's
  toolchain. The owner reports a playground of about 7 MB.
- **`rustc`'s WebAssembly procedural macros** (https://github.com/rust-lang/rust/pull/157709, a draft): the future
  loader for the macro bridge.
- **zust** (https://github.com/mizchi/zust): a fast alternative Rust compiler. It runs procedural macros natively, so
  it is not usable in a browser.
- **Declare** (https://davidtemkin.github.io/declarelang/ and its Hacker News thread,
  https://news.ycombinator.com/item?id=50622854):
  - diagnostics with a code, a span and a fix;
  - a verification ladder;
  - a drift check;
  - a help command;
  - one reference file for LLMs.

  Each ended at its root, as listed in row 551.
- **Slint** (https://github.com/slint-ui/slint), compared independently:
  - Its web target renders into a canvas without screen-reader support.
  - SlintPad previews only the `.slint` side.
  - Its royalty-free licence forbids exposing its APIs.

  Taken from it: accessibility identity for tests and agents, purity, state across reloads, a small footprint, and
  Markdown docs.
- **A2UI Express, OpenUI Lang, Slab, Exact:** a prompt and a compiler from one schema (already ours); errors held until
  a stream ends (taken); golden tests (already ours); one command surface for agents (agrees).

## Rejected, with reasons

| Rejected | Why |
|---|---|
| A JSON tree | a second language, and code generation to keep a draft |
| An `rsx` interpreter with a reflected registry | it reimplements Rust's rules for prop values |
| `FromDraft` conversions with a `model!` macro | a second description of the model, and a parity gate |
| Pre-expanding `rsx!` with a span map | the macro bridge gives the real spans |
| A facade crate only for drafts | what a draft needs is what every user needs: the library's prelude |
| Separate capability types for reads and writes | Rust's `&` versus `&mut` does the same job |
| Computing the accessibility tree ourselves | a second accessible-name algorithm; the browser is the oracle |
| Keeping transient UI state in components | a copy of what the platform owns |
| An LLM evaluation | replaced by the fix corpus and deterministic tests |
| Slint as the foundation | a canvas on the web, and its licence terms |
| Compiling the whole app in the browser without lazy loading | the measured sizes; viewing and structure edits do not need the compiler |
| The interpreter construction as the toolchain's fallback | it reimplements Rust's rules for prop values; a build server in the manner of Dioxus's playground reimplements nothing |

## Residue, all at boundaries

- People writing the prose correctly.
- Engine support for `contrast-color()`, View Transitions and the process isolation of sandboxed iframes.
- Text over images.
- Rust's grammar, for streaming.
- What Dioxus decides:
  - which edits hot reload applies;
  - runtime dependency tracking outside the prelude;
  - its macro crates.
- The download on the first logic edit, and the compiler-version lock.
- The patch to `rustc`'s macro loader, until upstream loads WebAssembly macros.
- Messages that no longer parse after an edit, and long logs that need a snapshot plus the tail.
- The maturity of the in-browser compilers.
- The prelude's Elm style differs from idiomatic Dioxus.

## Order

The owner's rule of 2026-11-07 decides it: "every row that would be needed whether or not the port happens comes
first". A port should not build code that a later row changes or deletes. Approved 2026-12-01 ("approved").

1. Row 547 (the justified wall shows the closed tile's placeholder; a shipped defect).
2. **Before the ports:** row 553, row 552, and row 542's step 2 remainder and step 4. Row 544's verdict comes before
   row 455, if the owner approves it.
3. **The ports, by yield.** Row 548 is built with row 455, and row 554 runs as a lane alongside, on its own files.
4. **After the ports:** row 549 (after row 456 rewrites the dialog's open path), the remainders the owner kept there
   (row 523's and row 535's, 2026-11-29), then row 551.
5. Any existing animation moves only after the owner's A/B approval, and each row repeats the Dioxus check when it
   opens.
