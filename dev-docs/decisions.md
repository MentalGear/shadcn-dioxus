# Owner decisions in force

An index, one line per decision: the decision, its date and the row (or doc) that carries the reasoning. **Current
decisions only**: one that is reversed or superseded leaves this page and stays in its row. A decision lives in its row;
the line here is the pointer, so when a row's text and this line disagree, the row wins and this line is fixed.

## Scope and product

- The library stays consistent with shadcn and builds on top of it: where shadcn has a pattern the names, props and defaults follow it, and the library adds what applications need beyond shadcn's set, the chat kit included. Pure shadcn parity is no longer the aim (owner 2026-12-03). A Markdown or rich-text editor, or
  any item that needs its own state management, stays out of scope and closed as such. 2026-10-21 ([`backlog.md`](./backlog.md), row [337](./backlog/done/337-text-editor-component-rich-text-markdown-composer.md)).
- Where shadcn has a pattern, follow shadcn: ToggleGroup gets `spacing` (default 2), Popover is non-modal by default.
  2026-10-10, 2026-10-13 (rows [155](./backlog/done/155-shadcn-parity-wave-group-1-the-invalid-ring.md), [169](./backlog/done/169-open-owner-question-should-popover-be-non-modal.md)).
- `VirtualList` and `VirtualGrid` stay two components (list and grid ARIA semantics differ) on one shared engine;
  `VirtualJustifiedGrid` packs variable-aspect items into gapless rows on it. 2026-10-20 (row [309](./backlog/done/309-virtuallist-and-virtualgrid-share-one-engine.md)).
- The upstream Dioxus colour ramp is deleted; theme fallbacks are shadcn Neutral. 2026-10-23 (row [373](./backlog/done/373-theme-defaults-are-shadcn-neutral.md)).
- The theme owns the baseline once: `--dx-root-line-height` defaults to `normal` and an app sets it (Tailwind apps set
  1.5); the interactive-element cursor is one theme option, `data-dx-interactive-element-cursor`. 2026-10-21 (row [328](./backlog/done/328-audit-2-declared-typography-every-text-or-icon.md)),
  2026-10-24 (row [381](./backlog/done/381-interactive-element-cursor-option.md)).
- Press feedback stays on for every pointer, and components that miss it are fixed. 2026-10-19 (row [295](./backlog/295-press-feedback-on-touch-taps-already-on-by.md)).
- Older WebKit and iOS momentum scrolling are not targets; old engines keep their native behaviour. 2026-10-23 (row [15](./backlog/done/015-scrollbar-gutter-on-older-webkit-ios-momentum.md)).
- RTL demos come last in a component's demo list; the docs header has no language switcher; the docs preview card keeps
  its near-white light tint (a docs-page detail). 2026-10-20, 2026-10-21, 2026-10-22 (rows [351](./backlog/done/351-rtl-demos-always-come-last.md), [354](./backlog/done/354-remove-the-docs-header-language-switcher.md), [285](./backlog/done/285-docs-preview-card-light-mode-tint.md)).
- No upstream engagement: local fixes and workarounds stay, nothing is filed with Dioxus or the forks. 2026-10-22 (rows [6](./backlog/done/006-upstream-engagement-where-fixes-land-open.md), [14](./backlog/done/014-nudge-dioxus-framework-issues-2962-onclose-4319.md)).
- Demo titles: the audit's 56 renames (78 `title.txt` files, one per directory a row named several) are applied, and
  `variant_title()` does its own word casing (a small word stays lowercase unless first) instead of a blanket CSS
  `text-transform: capitalize`, so a `title.txt` shows exactly as written. 2026-11-11 (row [399](./backlog/399-docs-review-demos.md), [`research/demo-title-audit-2026-11-07.md`](./research/demo-title-audit-2026-11-07.md)).

- Order: every row that can land before the JavaScript plan goes first, then the plan, then the final review (row 383);
  the order itself is [`STATUS.md`](./STATUS.md), "Next". 2026-10-26.
- JavaScript: the row 434 step 3 plan is approved with scope 2: the construct and two proof ports first (phase 0, rows
  444-450), then every other port as an ordinary row in order of JavaScript removed per hour; the uncertain ports go last,
  one at a time, with the old version switchable so the owner measures each. 2026-10-26 (row [434](./backlog/434-javascript-in-typescript-modules-not-rust-strings.md), [`js-interop.md`](./js-interop.md)).
- Renderer targets: web; native through the desktop and mobile webview now; Blitz (dioxus-native, which runs no
  JavaScript) later, when row 438's start conditions hold. No port makes the later Blitz arm harder. 2026-11-11 (rows
  [434](./backlog/434-javascript-in-typescript-modules-not-rust-strings.md), [438](./backlog/438-blitz-native-renderer.md)).
- Behaviour is decided in Rust: every behaviour's decision is one pure Rust function over typed inputs, the same
  function on every renderer. Where it must run on the page's thread, inside an event's dispatch (web and webview), it
  runs there as a small wasm module the bridge loads, the decision kernel; on Blitz it is a direct call. TypeScript is
  the bridge's transport and DOM adapter only: it carries events, applies effects and keeps the bridge's own ordering,
  and no component behaviour is decided in it. The kernel route stands on row 508's proof; if that proof fails, the owner
  decides again before any behaviour row opens. 2026-11-11 (rows
  [434](./backlog/434-javascript-in-typescript-modules-not-rust-strings.md),
  [508](./backlog/508-decision-kernel-proof.md), [509](./backlog/509-rust-decision-contract.md);
  [`js-interop.md`](./js-interop.md), "Named behaviours").
- **Every fact has exactly one owner, the party that cannot be wrong about it** (owner 2026-12-01, on the map of every
  feature up to where control ends: "OK, very good", then "very well, make sure all is documented properly"). The platform
  owns what it computes (focus, hover, scroll, selection, input composition, layout, accessible names, animations), the
  code owns the API (types, `///` comments, compiled examples), and the model owns app state. Everything else is derived
  from the owner or checked against it with the owner as the oracle; types enforce each owner's rules; a problem may
  remain only at a boundary the repository does not control. It continues the functional core of 2026-11-19, row 509's
  decision contract and row 542's item table. The map:
  [`research/drafting-ui-one-owner-per-fact-2026-12-01.md`](./research/drafting-ui-one-owner-per-fact-2026-12-01.md).
- A drafting mechanism for user- and LLM-generated UI is in scope as a product addition on top of the library (owner
  2026-12-01: "I was thinking about adding it as a drafting mechanism for user or llm generated UI"; the design
  approved the same day). Drafting is the library's ordinary authoring loop hosted in the browser: a draft is an
  ordinary Dioxus crate on the library's prelude, checked and compiled by the real `rustc` in the browser (loaded
  lazily, with Dioxus's macros inside it), run in a sandboxed iframe, and kept as the file itself. The order follows the
  rule of 2026-11-07 (a row needed whether or not the port happens comes first; owner 2026-12-01: "approved"):
  - before the ports: row 542's step 2 remainder and step 4, rows [553](./backlog/553-docs-output-one-composer-html-markdown-and-llms-txt.md) (docs output)
    and [552](./backlog/552-components-copy-no-platform-state-declared-semantics-rule-types-colour-contract.md)
    (components copy no platform-owned state, declared semantics, rule types, the colour contract);
  - alongside the ports, as a separate lane, after row 552: row
    [554](./backlog/554-the-prelude-one-model-changed-only-by-update-and-its-message-log.md) (the prelude);
  - after the ports: row 549 (after row 456), then row
    [551](./backlog/551-drafting-user-and-llm-generated-ui-compiled-in-the-browser.md) (the host), after rows 552
    and 554. The full order is in the research note's "Order" section.

  Each repeats the Dioxus check when it opens, and row 551 chooses its spikes only then.
- Contrast is the stylesheet's responsibility (owner 2026-12-01): colours are theme tokens in background and foreground
  pairs, a custom background derives its foreground in CSS (`contrast-color()`, or relative colour syntax), and text
  over an image takes a scrim token (row 552).

## Dependencies and supply chain

- Markdown parsing is an optional `markdown` component with `pulldown-cmark` pinned `=x.y.z`, default features off, only
  tables, strikethrough and task lists, a closed node tree and `SafeHref`; no other component may list a parser.
  2026-10-15 (row [213](./backlog/done/213-message-scroller-parity-with-the-original-folds.md), [`check-markdown-parser.sh`](./gates.md), [`check-cargo-dep-versions.sh`](./gates.md)).
- pnpm in `playwright/` and `preview/`: every direct dependency pinned exactly, a minimum release age of 30 days, no
  dependency install script. 2026-10-22 (row [359](./backlog/done/359-js-tooling-pnpm-minimum-release-age.md)).
- Supply-chain scope: SECURITY covers everything that builds or touches the project; performance budgets are measured on
  the closure users compile. 2026-10-23 ([`supply-chain/README.md`](./supply-chain/README.md), row [217](./backlog/done/217-dependency-audit-follow-ups-what-users-pay-for.md)).
- `dioxus-icons`: no shipped component depends on it any more (the lifted central `preview/src/components/icons/`
  covers every shipped icon need); confirmed, not a new decision. The 14 of its demo-only uses that duplicated an
  already-lifted glyph move to the central library too; the owner still decides between a dated D6 exception for the
  remaining ~70 decorative demo-only names and lifting those as well. 2026-11-11 (row [371](./backlog/371-dependency-evaluation-keep-lift-drop.md)).

## Process, gates and the merge queue

- CI is frozen: every workflow is `workflow_dispatch`-only, and only `mutants.yml` remains; `scripts/run-gates.sh` is the
  gate. 2026-08-30, workflows deleted 2026-10-24 (rows [33](./backlog/033-3-browser-playwright-on-every-push-pr-sharded.md), [4](./backlog/004-first-3-browser-ci-run-treat-as-calibration-not.md), [266](./backlog/266-repo-cleanup-archive-historical-dev-docs.md)).
- Lanes run the fast gates; the main loop runs one full gate run per merge batch; the build lock is first-come,
  first-served with merge gates first; 4-5 lanes per batch. 2026-10-18 ([`lane-rules.md`](./lane-rules.md), row [221](./backlog/done/221-infra-session-process-lessons-from-the-2026-10.md)).
- Nothing lives only in the container: lanes push after every commit, briefs live in the repo. 2026-10-19 (rows [250](./backlog/done/250-container-reset-loses-unpushed-work.md), [221](./backlog/done/221-infra-session-process-lessons-from-the-2026-10.md)).
- One session owns merges to main and deploys, in batches; the deploy runs the full Playwright suite on a release build
  once. 2026-10-21 ([`lane-rules.md`](./lane-rules.md), rows [321](./backlog/done/321-one-merge-queue-owner-for-main-batch-one.md), [322](./backlog/done/322-run-the-full-release-suite-per-deploy-not.md)).
- Cargo gates are reused when their inputs are byte-identical; only the warm release validation tree is kept.
  2026-10-21 (rows [320](./backlog/done/320-skip-the-cargo-gates-when-the-rust-tree.md), [324](./backlog/done/324-keep-warm-release-target-trees-for-validation-and.md)).
- The fast loop: iterate on `dx serve`, verify with the diff-based `test:changed`, leave the full suite to the batch.
  2026-10-21 (row [326](./backlog/done/326-lanes-iterate-with-dx-serve-hot-reload-and.md)).
- Change only what a measurement shows holds up (test-speed and gate-speed work). 2026-10-21 (rows [331](./backlog/done/331-audit-5-delete-the-sweeps-that-a-static.md), [320](./backlog/done/320-skip-the-cargo-gates-when-the-rust-tree.md)).
- Subagents do the delegated work on the lowest tier a complexity assessment says fits: Haiku, then Sonnet, then Opus
  for judgment over a whole design; a higher tier never stands in for a rate-limited lower one; the evidence log of
  `agent-model-fit.md` is closed. 2026-10-20, 2026-10-24, 2026-11-12 ([`agent-model-fit.md`](./agent-model-fit.md), row [266](./backlog/266-repo-cleanup-archive-historical-dev-docs.md)).
- Work is checked for a local minimum at fixed points (a batch's dispatch and merge, a blocked lane, a third patch, a
  stacked workaround, a doc that contradicts the source); on a yes, the issues are taken apart and their highest shared
  root is fixed by construction. 2026-11-12 ([`../agent-rules/code-rules.md`](../agent-rules/code-rules.md)).
- The decision kernel stands (row 508, verdict `KERNEL`, 2026-11-12; an adversarial review upheld it with one blocking
  condition, carried in row 509: the adapter's field lists and wire keys are generated from the Rust input types and a
  gate holds the kinds equal to the kernel's exports). The proof's fixed 50,000-byte line is replaced by a gzip-size
  ratchet and a first-call budget. 2026-11-12 (rows 508, 509; [`research/decision-kernel-proof.md`](./research/decision-kernel-proof.md)).
- Decisions reach the owner taken apart: whatever evidence, a rule or a recorded decision settles is acted on and
  reported; for the rest, one best construction is put forward to approve, not a list of options. 2026-11-12
  ([`../agent-rules/session-and-backlog.md`](../agent-rules/session-and-backlog.md)).
- The docs site is built from the library's own components (no native `details`/`summary`). 2026-10-19
  ([`check-docs-own-components.sh`](./gates.md)).
- Code comments describe only the current state; history is linked to its row, not retold. 2026-10-20
  ([`history-in-comments.md`](./history-in-comments.md), row [266](./backlog/266-repo-cleanup-archive-historical-dev-docs.md)).
- The repo cleanup (archive, trim, generated `gates.md`, `decisions.md`) runs in the Round 6 sweep, before the file split
  (267), the Rust style items (355), the final sweep (365) and the suite prune (152b). 2026-10-19, extended 2026-10-20
  (rows [266](./backlog/266-repo-cleanup-archive-historical-dev-docs.md), [267](./backlog/done/267-split-oversized-source-files-into-modules.md), [355](./backlog/done/355-adopt-google-rust-style-guide-items.md), [365](./backlog/done/365-final-sweep-refactor-and-root-cause-review.md), [152](./backlog/152-test-suite-review-revisit-the-playwright-suite.md)).
- Google Rust style items adopted: a workspace lint table, `unwrap_used` denied in primitives and cli, `must_use` on
  builders, `#[expect]` with a reason, and the conventions in [`guides/rust-conventions.md`](./guides/rust-conventions.md).
  2026-10-21 (row [355](./backlog/done/355-adopt-google-rust-style-guide-items.md)).
- Remote branch deletion needs the owner's explicit go; none is deleted without it. 2026-10-24 (row [266](./backlog/266-repo-cleanup-archive-historical-dev-docs.md)).
- A question for the owner is first deconstructed to its root cause and solved by construction; only what is still
  open after that (an exception under C23 D6, a device check, a taste call with no better version) goes to the owner,
  with a recommendation. 2026-11-06.
- Controlled-versus-uncontrolled guidance is written once (`/docs#controlled`) and each component page's block is
  generated from its own props, so it cannot drift or be missing. 2026-11-06 (rows 392, 387).
- Order (owner 2026-11-07): phase 0.1 of the JavaScript plan first (done as far as its artefacts exist), then every row
  that is needed whether or not the port happens, then the rest of the plan. `STATUS.md` "Next" carries the order.
- A JS-volume ratchet raise is never paid for by shortening a readable name (the ratchets measure text, not code;
  row 505 proposes counting tokens so a rename or reformat stops mattering). A reversal of such a shortening is
  granted at face value through the normal grant row. 2026-11-11 (row [505](./backlog/505-js-lit-counts-lines-not-bytes.md), PR #169).
- The code graph explorer lives in its own repository, MentalGear/code-analyser (owner's request: "Would it make
  sense to extract the code analyser into its own repo? If so, please do."); this repo keeps only its project config
  `.codegraph/project.py` (the comment tokenizer `scripts/comment-scan.py`, the build lock, the component mapping,
  pairing and spec edges) and the runner `scripts/codegraph.sh`. Supersedes the 2026-11-11 placement under
  `scripts/codegraph/`. 2026-11-19 (row [486](./backlog/486-code-graph-explorer-tools-codegraph.md)).
- The code analyzer's comment analysis gets its own standing backlog row, separate from row 486 (the tool itself),
  so each pass's findings and follow-ups keep one home. Pass 1 (owner-requested, `preview` out of scope) fixed two
  stale names in `primitives` (`SelectRoot` to `Select`, two invented Command methods to the real `set_open`) and
  left three follow-ups: an N1 citation-rule gap, N4's duplicate comment blocks in the menu family and the date
  pickers as input for the Rust port, and an M3 metric-accuracy note. 2026-11-11 (row
  [507](./backlog/507-codegraph-comment-analysis-findings.md)).
- A release-suite failure found while deploying is never forced through with `DEPLOY_SUITE=skip`: that switch is for
  an emergency fix only. Two unconfirmed failures on `b78c231e` park the deploy as backlog row 506 instead, for the
  next session with a clean machine and the time to let a rerun finish. 2026-11-11.
- JavaScript size raises are the main loop's to record (owner 2026-11-14: "you can handle js raises from now on
  yourself"): the `js-grant` columns of a row and the raise notes of the volume, behaviour and kernel budgets are set
  from the measured growth at merge and reported after the fact with the numbers. Restated 2026-12-01 ("you can approve
  JS raises yourself when they make sense, we only need to mechanism so you know that it is not expanding unnecessary"):
  the grant row at the merge base, the ratchet's raise note and the report are that mechanism. Allow-table rows (a new qualified
  call in the preview, a hot event, a legacy script) stay the owner's.
- Chart tooltips hide on scroll where their position cannot follow the page (owner 2026-11-14: "hide on scroll"), row
  [517](./backlog/done/517-chart-tooltip-on-the-tooltip-layer.md).
- An entry animation does not depend on `@starting-style` or on animating from `display: none`, anywhere in the
  library (owner 2026-11-14: "good to fix the same pattern everywhere"), row
  [516](./backlog/done/516-overlay-entry-motion-without-starting-style.md). The engine that showed the missing
  chart-tooltip fade-in was Firefox (owner 2026-11-14); the construction removes the dependency, so the report is
  closed without a Firefox run (owner: "we can mark this as done"). The modal dialog family does it with a delayed open
  state plus a transition (the `<dialog>` is rendered a frame before `data-open`), not a keyframe: a close in the middle
  of a keyframe entry cancels it and snaps the panel shut, a transition reverses. The entering frame is its own state (`data-entering`), so a press on the first frame is not
  lost and the exit alone is inert (`data-closed` carries `pointer-events: none`).
- The main loop merges its own batches and deploys them without asking once the full gates and the release suite are
  green on the batch tree (owner 2026-11-13: "propose next batch, and when this is done pr & merge by you continue
  with it"; 2026-11-14: "pr & merge when green"). It stops for the owner at a scope the owner names: "you can finish
  phase 0, then wait and report" (2026-11-14); every phase 0 row had landed by 2026-11-16, three in part with their
  remainders assigned to later rows, so the next lanes wait for the owner's go ([`STATUS.md`](./STATUS.md), "Next").
- A question about behaviour is answered from the code before a browser samples it (owner 2026-11-14: "before it
  samples with playwright, check if it can solve it just from code").
- Before an existing construction is changed, its reason is looked up (git history, the row, the comment) and either
  kept or shown not to hold any more (owner 2026-11-14, on the overlays' fade-in from `display: none`: "make sure it
  wasnt made like this for a reason before changing those").
- Approved 2026-11-14 (owner: "I approve your recommendation for generalizing the components and tooltip as well"):
  row 519 (landed), the `HoverSurface` follow-on (row [528](./backlog/done/528-hoversurface-tooltip-and-hovercard-as-one-surface.md))
  and row [517](./backlog/done/517-chart-tooltip-on-the-tooltip-layer.md) (the chart tooltip on the `Tooltip`'s layer).
- The receipt rule is standing (owner 2026-11-19: "yes, make the receipt rule standing"): a delegated report's findings
  carry receipts in a ledger and `scripts/report-receipts.py` checks them before the main loop relays anything
  ([`agent-rules/delegation-and-models.md`](../agent-rules/delegation-and-models.md)).
- The overlay memory growth is negligible and goes far off in the backlog (owner 2026-11-19: "this seems neglible. if you
  concur, just record it far off in the backlog."); row [534](./backlog/534-overlay-memory-growth-per-cycle.md), not scheduled.
- The TigerStyle slice is agreed (owner 2026-11-19: "I agree with your recommendations"): kernel lints and assertions and a
  shrink-only count of long non-component functions, row [533](./backlog/533-tigerstyle-slice-kernel-and-function-length.md);
  the other rules stay out, with the reasons in the note.
- Steps 1 and 2 of the functional-core construction are approved as one row that takes over the gate half of rows 533
  and 537 (owner 2026-11-19: "yes for 1 and 2"): a generated `syn` item table read by the gates, and handler decisions as
  pure outcome functions. Step 3, the code graph explorer reading the table, was approved later (next entry); row
  [542](./backlog/542-one-generated-item-table-read-by-the-gates.md).
- Step 3 of row 542 is approved in the form the row states (owner 2026-11-19: "ok"): typed facts stay with the compiler
  index, syntactic facts come from this repository's item table and replace the explorer's regular-expression item scan.
  It is built after the table passes its proof; the tool half is in `MentalGear/code-analyser`, a separate repository
  (row [542](./backlog/542-one-generated-item-table-read-by-the-gates.md)).
- The order of rows 529-542 is option A (owner 2026-11-19: "A"): rows 529 and 530 (the CLI fix and the transactional
  install), 542's first lane, 532 and 533's kernel items join the next batch beside rows 528, 523 and 517; row 535 follows
  port row 456; rows 536, 540, 541, 538, 539, 531 and the rest of 537 land before the final review (row 383); row 534 is
  not scheduled. The lanes still wait for the owner's go ([`STATUS.md`](./STATUS.md), "Next").
- The lightbox motion belongs in the library (owner 2026-11-19, asked "Does the effect belong in the library at all?":
  "yes"); row [535](./backlog/535-lightbox-fly-in-from-the-clicked-item.md), not scheduled.
- The library gets a Lightbox component as a composition of Dialog and Carousel with the fly-in of row 535 (owner
  2026-11-21, asked "should we also add a lightbox component ? basically just a slider in a modal with the optional fly-in /
  out activated and a data input for the content of the lightbox ?"; zoom and a thumbnail strip are non-goals of its first
  version: "ok"); row [543](./backlog/543-lightbox-component-slider-in-a-modal.md), after row 535, not scheduled.
- The 2026-11-19 evaluation is documented in the repository (owner: "properly document all"): the note
  [`research/repo-evaluation-2026-11-19.md`](./research/repo-evaluation-2026-11-19.md) with its evidence directory
  ([`research/repo-evaluation-2026-11-19/`](./research/repo-evaluation-2026-11-19/README.md)) and rows 529-534, 536-541.
- The first batch of option A starts (owner 2026-11-27, asked "Does the next batch get your go now (rows 529 and 530,
  542's first lane, 532 and 533's kernel items), and does that cover rows 528, 523 and 517 as well?": "Ok"). The same
  answer files the two additions of the 2026-11-20 evaluation into row 542 and keeps swipe-to-dismiss out of the first
  version of the Lightbox (row 543).
- The kernel manifest is regenerated with `scripts/build-kernel.sh` when the kernel's sources change and its bytes do not
  (owner 2026-11-28: "Yes, regenerate it"); row 533's lints and assertions left `decision-kernel.wasm` byte-identical.
- Row 517 keeps the chart tooltip's slide between points (owner 2026-11-28: option A, "keep the slide"): one point-anchor
  element moves with a CSS transition and the tooltip is anchored to it.
- Row 528's `hidden` write in HoverSurface needs no grant: the owner approved counting it with a granted raise (2026-11-28),
  and the gate's closed table then showed that a lower-case `hidden` on a `div` is not a page-written slot, so the gate is
  right not to count it and nothing is raised (row 537 records the check).
- The lightbox comes before any new Rust porting work, row [535](./backlog/535-lightbox-fly-in-from-the-clicked-item.md) first
  and then row [543](./backlog/543-lightbox-component-slider-in-a-modal.md) (owner 2026-11-28: "also put the lightbox before
  starting new rust porting work"). Row 535's close half builds on today's `use_animated_open` exit path without rewriting
  it, and row [456](./backlog/456-port-3-ov-overlay-core-escape-dismiss-open-focus.md) keeps the fly-out working when it
  rewrites that function (the 2026-11-19 order of these two rows, after 456, is superseded). 2026-11-28 (rows [535](./backlog/535-lightbox-fly-in-from-the-clicked-item.md) and [543](./backlog/543-lightbox-component-slider-in-a-modal.md)).
- Only the Lightbox's version 1 comes before the port (owner 2026-11-28: "only lightbox v1 before the rust port, not the
  full version"): row [535](./backlog/535-lightbox-fly-in-from-the-clicked-item.md)'s fly-in on the modal Dialog, which
  version 1 uses, then row [543](./backlog/543-lightbox-component-slider-in-a-modal.md)'s version 1. The fly-in for the
  rest of the dialog family and the features beyond version 1 (zoom, a thumbnail strip, video, deep links,
  swipe-to-dismiss) come after the ports.
- Row [544](./backlog/544-evaluate-scroll-driven-sheet-for-drawer-and-swipe-components.md), the evaluation of React
  Aria's scroll-driven sheet for the Drawer and the other swipe and drag components, sits before the ports and starts
  only with the owner's approval (owner 2026-11-28: "dont run this now, but backlog at the relevant place (probably
  before the rust port?)" and "require my approval before starting the 'native-scroll hack' evaluation, as it is rather
  expensive"). Its verdict is due before row 455 ports the Drawer's gestures.
- The CSS budget of row 532 starts at the merged batch's measured values (owner 2026-11-28: "Yes, start from merged
  values"): rows 523 and 528 changed the theme stylesheet after the budgets lane first measured, so the table is written
  from the release suite's build of the merged tree.
- The per-frame recorder in `playwright/chart-entry-animation.spec.ts` carries a `rest-ok` marker (owner 2026-11-28: "Add
  the rest-ok marker"): it samples the chart's entry motion on every frame before page scripts run, which is the case the
  at-rest gate's marker exists for; the chart specs' other eleven box reads use the at-rest helpers.
- Row 535's fly-in may add two `onmounted` handles (owner 2026-11-29: "Grant the raise"): it reads the clicked item's and
  the dialog media's rectangles through their `MountedData`, one handle per element, which `check-hot-events` counts; row
  535 carries `js-grant: mounted=2`, recorded on main ahead of the batch (owner: "Yes, grant PR first") because the
  ratchet reads a grant only from a row open at the merge base.

- The two remainders that wait for the ports stay there (owner 2026-11-29, asked whether to build them in the batch of
  2026-11-29: "Keep both after the ports"): row [535](./backlog/535-lightbox-fly-in-from-the-clicked-item.md)'s fly-in for
  AlertDialog, Sheet, Drawer and the modal Popover, and row [523](./backlog/523-edge-and-floating-close-mid-entry-under-a-keyframe.md)'s
  non-modal floating and non-`<dialog>` edge panels, whose delayed open state goes with row
  [456](./backlog/456-port-3-ov-overlay-core-escape-dismiss-open-focus.md)'s rewrite of `use_animated_open`.
- Row [543](./backlog/543-lightbox-component-slider-in-a-modal.md)'s Lightbox may raise the CSS budget of row 532 (owner
  2026-11-29: "Grant, from merged build"): its stylesheet adds 557 B to the shared component bundle every page loads, and
  its own page is new, so `scripts/check-output-budgets.css.budgets.tsv` is written from the release build of the merged
  batch of 2026-11-29 once its suite is green.
- The fly-in runs on same-document View Transitions, not on a FLIP of the real media nor on a caller-defined ghost (owner
  2026-11-30: "record it"): the source and the target share a `view-transition-name` for the flight, the browser flies and
  cross-fades their own pixels above the top layer, a close mid-entry reverses the flight's animations, and an engine
  without the API gets the plain fade. The pointer is captured for the flight's duration, which is not a UX issue (owner:
  "the pointer being briefly unavailable after a user-interaction and during a transition is really not a UX issue").
  Row [546](./backlog/done/546-fly-in-through-view-transitions.md) builds it after row
  [545](./backlog/done/545-lightbox-opens-in-place-at-any-index.md).
- An animation that exists today moves onto a new mechanism only after the owner approves an A/B of it (owner 2026-12-01:
  "for already existing animation mechanism there must be a A/B test to the user (me) for approval before it can be
  ported"): the old and the new ship side by side on the preview behind a URL switch (row
  [443](./backlog/443-owner-measurement-kit-perf-recorder-and-impl-switch.md)'s `?dx-impl`), the owner compares them on
  their own devices, and the old one is deleted only after the approval. It governs the moves onto row
  [548](./backlog/548-public-gesture-primitive-an-axis-with-snap-points.md)'s gesture primitive and row
  [549](./backlog/549-public-view-transition-primitive.md)'s view-transition primitive; a use with no animation today
  needs no A/B.
