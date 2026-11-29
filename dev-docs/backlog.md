# General backlog -- open rows

One file per row. Everything outstanding across the plan, the harness and the follow-ups found during execution
lives in `dev-docs/backlog/`; **this file is only the generated index of the OPEN rows** and
[`backlog-done.md`](./backlog-done.md) the generated index of the done ones. A citation such as
"`dev-docs/backlog.md` row 116" (about 250 files and 530 comments carry one) resolves by id: look in the table below
for an open row and in `backlog-done.md` for a finished one, or glob `dev-docs/backlog/*116-*` and
`dev-docs/backlog/done/*116-*`.

## Scope

**Owner rule (2026-10-21): the library keeps to primitives and shadcn element parity**, even where an element is more
complex (the chat kit counts as parity). Bigger stateful items that need their own state management, such as a
Markdown or rich-text editor, belong to a higher-level framework or an external library, not to this backlog; a row
proposing one is closed as out of scope (row 337 is the first).

## How it works

- **Open rows:** `dev-docs/backlog/<NNN>-<slug>.md` (`NNN` = the zero-padded row id, never renumbered, ids are never reused).
- **Done rows:** the same file under `dev-docs/backlog/done/` once its status starts with LANDED / FIXED / RESOLVED /
  CLOSED / SUPERSEDED / DONE and names no open remainder. Anything partly done stays in the open set. A done row keeps
  its front matter, the four sections and a short summary with the landing commit or PR; the long narrative lives in
  git history (code cites rows by id, so the file stays).
- **A row file** has front matter (`id`, `title`, `status`, `size`, `area`, `updated`) and four sections, in this
  order: `## Item`, `## Status / trigger`, `## Size`, `## Detail`. `title`, `area` and `updated` are hand-editable
  (`area` is a coarse tag, `updated` the latest date the row mentions); `status` and `size` are derived from their
  sections.
- Sub-ids such as "row 31a / 31b" or "item 21" in citations live inside that row's file (31, 21).
- **To add a row:** pick the next free id (the highest id in the two indexes, plus one), copy any row file, rename it
  `<NNN>-<slug>.md`, fill the front matter and the four sections.
- **To update a row:** edit its sections (append dated notes to Detail, change Status / trigger when it lands). When it
  lands, close it with `scripts/backlog-close.sh <id>... [--status "LANDED in <ref>"]`, never by `git mv`: it refuses,
  naming file and line, while something still names the row (an owner-`row` column of a `scripts/*.tsv` allow or callers
  table, derived from the table's header comment; an open row's `Depends on:` bullet that does not say the row is
  settled, by a link into `done/` or `(landed)` after it; a `js-grant:` the ratchet still reads, unless
  `--grant-spent`); otherwise it moves the row, repairs the links to and from it, writes a CLOSED status when the
  row's own does not start with a closing word, and runs `scripts/backlog-index.sh`. `scripts/check-backlog-index.sh`
  runs the same reference check, so a row moved by hand is caught too.
- **Then run `scripts/backlog-index.sh`** (syncs `status`/`size`, rewrites both indexes) and commit the row file and
  the index files together. `scripts/check-backlog-index.sh` (a `run-gates.sh` gate) fails on a stale index, a missing
  front matter field, a duplicate id, a row in both sets, and a broken relative link under `dev-docs/`.
- Never hand-edit between the GENERATED markers; edit this header freely.
- The current order of work is in [`research/backlog-order-2026-10-18.md`](./research/backlog-order-2026-10-18.md) and the
  live state in [`STATUS.md`](./STATUS.md). The original monolithic file (244 rows at `de7059ba`) and its narrative
  sections are in git history before row 266's cleanup (`3c584cc2`).

<!-- BEGIN GENERATED: scripts/backlog-index.sh rewrites everything up to END; edit the row files, not this block -->

## Open rows (77)

| # | Item | Status / trigger | Size | Area |
|---|---|---|---|---|
| [4](backlog/004-first-3-browser-ci-run-treat-as-calibration-not.md) | First 3-browser CI run — treat as calibration. Not done — see 2026-09-04 Notes below for what's now known and… | WAITING ON OWNER: CI reactivation (off until further notice, 2026-08-30). The GitHub-hosted… | S–M | ci |
| [23](backlog/023-preview-s-desktop-feature-lacks-dioxus.md) | preview's desktop feature lacks dioxus-primitives/web — a webview-backed desktop build would render the… | WAITING ON OWNER: a desktop build (needs gtk / webkit2gtk, absent in the sandbox). The fix is in… | S | overlays |
| [28](backlog/028-verify-the-2026-09-02-ios-keyboard-anchor.md) | Verify the 2026-09-02 iOS-keyboard anchor-tracking fix (use_anchor_position_fallback… | WAITING ON OWNER: re-test on a real iPhone after deploy. The fix is in; the sandbox has no WebKit… | S to verify | overlays |
| [30](backlog/030-verify-the-2026-09-02-touch-text-entry-font.md) | Verify the 2026-09-02 touch text-entry font-size floor… | WAITING ON OWNER: re-test on a real iPhone after deploy. The fix is in; Playwright's iPhone 13… | S to verify | tests |
| [33](backlog/033-3-browser-playwright-on-every-push-pr-sharded.md) | 3-browser Playwright on every push/PR, sharded — dignifiedquire/dx-components runs chromium+firefox+webkit… | WAITING ON OWNER: CI reactivation (off until further notice, 2026-08-30); then it is a… | S | ci |
| [152](backlog/152-test-suite-review-revisit-the-playwright-suite.md) | Test-suite review: revisit the Playwright suite (~1,786 tests, ~21 min on a release build with 4 workers) for… | IN PROGRESS 2026-10-24. Done: 152a (below); the shared-page fixture, through rows 327, 358 and 334… | M | tests |
| [153](backlog/153-native-find-in-page-for-windowed-virtual-lists.md) | Native find-in-page for WINDOWED virtual lists: keep per-item text in the DOM as hidden="until-found"… | Left: a Firefox 139+ and Safari 26.2 run of the find bar, and a release-build mount timing for 100k… | M | virtual |
| [170](backlog/170-cross-component-css-overrides-190-sites-in-12.md) | Cross-component CSS overrides: 190 sites in 12 sheets declare, in one component's stylesheet, a property that… | BURNED DOWN 2026-10-24: baseline is 25 sites in 1 sheet (sidebar dropdown panel placement, a stated… | M (the decision and the prototype are… | theme |
| [266](backlog/266-repo-cleanup-archive-historical-dev-docs.md) | Repo cleanup: archive historical dev-docs, trim CLAUDE.md and the big dev docs, split backlog.md | Left: deleting the stale remote branches (the owner said go on 2026-10-26, but this environment's… | M-L | process |
| [268](backlog/268-select-scroll-buttons-and-item-aligned-position.md) | Select scroll buttons and position=item-aligned | Only the native (Blitz) arm is left: position=item-aligned emits data-position there and nothing… | S (native arm only) | select |
| [295](backlog/295-press-feedback-on-touch-taps-already-on-by.md) | Press feedback on touch taps: already on by default, so check why taps don't show it | WAITING ON OWNER: iPhone re-test of press feedback on /component/tabs/, /component/menubar/… | S (or none) | theme |
| [296](backlog/296-combobox-list-drifts-from-its-input-on-ios-after.md) | Combobox list drifts from its input on iOS after long scrolling | Fixed by row 477 (landed in PR #156, deployed); closes with 477 after the owner's iPhone run. Root… | M + device check | overlays |
| [305](backlog/305-side-drawer-scrolling-its-content-also-drags-the.md) | Side drawer: scrolling its content also drags the drawer sideways (iOS) | WAITING ON OWNER: iPhone re-test of the side drawer (scroll its content, the drawer must not drag… | S–M | primitives |
| [371](backlog/371-dependency-evaluation-keep-lift-drop.md) | Dependency evaluation: keep, feature-gate, replace, lift or drop (rule of 2026-10-23) | PARTLY APPLIED, OPEN (2026-11-11). Unparked by the owner 2026-10-24; the dependency review's… | S each outcome | build |
| [372](backlog/372-scroll-fade-overlay-scrollbar-hybrid.md) | Scroll fade: transition the edge depths (landed) and paint the fade as gradients where the scrollbar is an overlay (deferred) | WAITING ON OWNER: part 1, the overlay-scrollbar hybrid, is deferred ("leave mask for now"); reopen… | M | primitives |
| [383](backlog/383-adversarial-review-board.md) | Adversarial review board: independent expert reviewers attack the finished library, last item of the backlog | BACKLOG. Runs last: after row 365's proposals are answered and every other engineering row has… | M | process |
| [387](backlog/387-docs-clarity-review.md) | Standing docs-clarity review: a technical-writer pass over every component's docs and props for implicit behaviour | STANDING. Run after every round that adds a component or changes a public prop, and before row… | M | docs |
| [399](backlog/399-docs-review-demos.md) | Demo batch from the docs review | Both halves landed in PR #166 (2026-11-06). The Detail's 2026-10-25 owner items (the demo rename… | S | docs |
| [412](backlog/412-csp-meta-tag.md) | Docs site: a Content-Security-Policy `&lt;meta&gt;` tag | OPTIONAL: needs owner approval before it is adopted or scheduled (owner 2026-10-24). Not part of… | S | build |
| [413](backlog/413-property-tests-and-miri.md) | Property tests and Miri on the pure logic | OPTIONAL: needs owner approval before it is adopted or scheduled (owner 2026-10-24). Not part of… | M | tests |
| [414](backlog/414-formal-proof-spike.md) | Spike: formal proofs of one headless model (Kani, optionally Aeneas to Lean) | OPTIONAL: needs owner approval before it is adopted or scheduled (owner 2026-10-24). Not part of… | M | research |
| [415](backlog/415-pin-actions-to-shas.md) | Pin GitHub Actions to commit SHAs | OPTIONAL: needs owner approval before it is adopted or scheduled (owner 2026-10-24). Not part of… | XS | build |
| [434](backlog/434-javascript-in-typescript-modules-not-rust-strings.md) | Cut JavaScript to what Rust cannot do: audit every eval block, move the rest into Rust, TypeScript only for the remainder | BACKLOG. Umbrella for rows 444-467 (the step 3 plan; the paper review is closed after seven rounds… | L | primitives |
| [438](backlog/438-blitz-native-renderer.md) | dioxus-native (Blitz) as a supported renderer: parked, research-gated, after row 434 | PARKED. Start when all of these hold: 1. Dioxus 0.8 is stable and the primitives build on it. 2.… | Estimates from the research: tier 0 M… | primitives |
| [442](backlog/442-desktop-cadence-harness-and-desktop-pass.md) | Desktop proof for the JS plan: a desktop-cadence web build, Playwright WebKit and Firefox, and a recorded desktop-pass stamp | BACKLOG. Filed 2026-10-26 from the row 434 step 3 adversarial board. The bridge-latency hook… | M | tooling |
| [443](backlog/443-owner-measurement-kit-perf-recorder-and-impl-switch.md) | The owner's measurement kit for the row 434 ports: __dxPerf, bridge delay and spin, and the ?dx-impl legacy switch | BACKLOG. Filed 2026-10-26 from the row 434 step 3 adversarial board. The bridge-delay hook is… | M | tooling |
| [444](backlog/444-gate-half-of-lane-3-0b-grants-bans-and-witness-presence.md) | Phase 0.1: the gate half of lane 3.0 (grant rows, sink and setter bans, FORBIDDEN_VERBS, gates over existing artefacts only) | LANDED in PR #167 (2026-11-07), phase 0.1's gates over the artefacts that exist: the grant rule and… | L | tooling |
| [446](backlog/446-phase-0-6-witness-harness-and-the-first-witnesses.md) | Phase 0.6: the witness harness and the first witnesses | LANDED 2026-11-14 in one batch with row 509, on top of it, under the owner's grant of the same day.… | L | tests |
| [447](backlog/447-phase-0-7-the-order-runtime.md) | Phase 0.7: the order runtime (inbound pump, slot fence, slot table, focus owner, boot, scroll classifier spike) | LANDED 2026-11-14 with the batch of that date, as far as the row's file list allows; row 515 holds… | M | primitives |
| [450](backlog/450-phase-0-5-dxbridgestats-and-the-latency-session.md) | Phase 0.5: __dxBridgeStats, a desktop smoke launch and the one latency session | APPROVED 2026-10-26 (owner: "okay for the plan"; scope 2, the recommended default, since no scope… | M | tooling |
| [452](backlog/452-port-3-pl-placement-anchor-fallback-and-the-paint-safe-gate.md) | Port 3.PL: placement (T1, T2, T8-T12, S1), the paint-safe gate and the boot probe | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | L | overlays |
| [453](backlog/453-port-3-pv-preview-glue-and-platform-rule-rows.md) | Port 3.PV: preview glue (V3-V23) with the V14 allowlist row and the Ctrl/Cmd+B platform rule row | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | M | preview |
| [455](backlog/455-port-3-gs-gestures-slider-resizable-drawer-toast-pan.md) | Port 3.GS: gestures and toast (L21, L28-L30, O1, O3, O5 with the pan behaviour, V17) | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | L | primitives |
| [456](backlog/456-port-3-ov-overlay-core-escape-dismiss-open-focus.md) | Port 3.OV: overlay core (L1-L3, L5-L9, L16-L17, L22, L26) with openFocus | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | L | overlays |
| [457](backlog/457-port-3-vs-virtual-settle-and-the-scrollowner-behaviour.md) | Port 3.VS: virtual settle (W1-W7) and the scrollOwner one-shot kind | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | M | virtual |
| [458](backlog/458-port-3-fc-form-and-input-primitives-and-the-native-slot-kinds.md) | Port 3.FC: form and input primitives, label click, and the native slot owners | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | L | inputs |
| [459](backlog/459-port-3-sl-scroll-lock-l10-l11-l13.md) | Port 3.SL: scroll lock (L10, L11, L13) | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | M | overlays |
| [460](backlog/460-port-3-hv-frame-rate-vdom-handlers.md) | Port 3.HV: frame-rate vdom handlers (the check-hot-events baseline) | BACKLOG. Deferred and conditional (round 7): the row 434 step 3 plan is approved (2026-10-26, scope… | M | primitives |
| [461](backlog/461-port-3-pw-pre-wasm-generation-from-one-ts.md) | Port 3.PW: generate the pre-wasm copies from one TypeScript file (L15, V1, V2) | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | S | build |
| [462](backlog/462-port-roving-focus-78-set-focus-sites.md) | Port: roving focus (about 28 real DOM focus writes in 18 files through the focus owner), conditional on the focus-write witness | BACKLOG. Conditional (round 7): exists only if the phase-0 focus-write witness is red; the row 434… | L | primitives |
| [463](backlog/463-port-3-fz-freeze-legacy-scripts-behind-legacy-impl.md) | Measured group support: 3.FZ freeze (legacy message scroller and carousel scripts into ts/legacy behind legacy-impl) | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | M | primitives |
| [464](backlog/464-port-3-ca-carousel-rust-arms-next-to-the-frozen-legacy.md) | Measured port 1: 3.CA carousel (C1-C4, C6, L20) as Rust arms next to the frozen legacy arm | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | L | components |
| [465](backlog/465-port-3-ms-message-scroller-sticktoend-and-native-anchoring.md) | Measured port 2: 3.MS message scroller (the Rust invariant, native anchoring as accelerator, stickToEnd on every engine) | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | L | components |
| [466](backlog/466-port-3-wb-wheel-band-pure-rust-classifier.md) | Measured port 3: 3.WB wheel band (C5 to a pure Rust classifier) | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | M | components |
| [467](backlog/467-port-legacy-removal-keyed-to-the-verdict.md) | Measured group: legacy removal, keyed to each port's verdict.json | APPROVED 2026-10-26 (scope 2): after phase 0, taken as an ordinary row in order of JavaScript… | S | primitives |
| [469](backlog/469-bug-text-typed-before-hydration-is-wiped-on-the-ssg-site.md) | Bug: text typed before hydration is wiped by the first post-hydration render on the SSG site | QUESTION TO OWNER 2026-10-26: the owner asked where typing before hydration happens naturally… | M | inputs |
| [471](backlog/471-bug-datatransfer-setters-are-no-ops-on-desktop.md) | Bug: DataTransfer setters in rsx drag handlers are silent no-ops on desktop | APPROVED 2026-10-26 by the owner ("Ok for the rest", backlog thread); for the next session (owner… | S | primitives |
| [473](backlog/473-bug-date-picker-segments-let-the-browser-edit-the-vdom-text-node.md) | Bug: date picker segments let the browser edit the text node the vdom also writes | MERGED in PR #159 (c16027cc), DEPLOYED in 1ea333fa. Open: an Android run (not done) and the… | M | components |
| [476](backlog/476-ios-checkbox-and-radio-taps-lag-on-the-home-page.md) | iOS: checkbox and radio taps lag about a second on the home page (Filter results demo, Radio Group card) | IN PROGRESS (lane tap-lag-476, 2026-10-31). The lag does not reproduce in Chromium, so the fix… | M | components |
| [477](backlog/477-anchored-overlays-placed-in-document-coordinates.md) | Anchored overlays are placed in document coordinates (absolute top-layer panels, transform-only), CSS anchoring kept where supported | LANDED in PR #156 (main 7d50e068), deployed; open: the owner's iPhone run (keyboard up, scrolling… | L | overlays |
| [478](backlog/478-overlay-defaults-to-base-ui.md) | Overlay and control defaults follow Base UI (menu check items, Combobox keys, Tooltip, NavigationMenu timing, Select, carousel RTL) | PARTIAL. Items 1, 2, 3, 5 and 6 are done and deployed (PR #156); item 4's open delays landed in PR… | S each | overlays |
| [479](backlog/479-scroll-lock-method-and-the-touch-carve-out.md) | Scroll-lock method: Base UI's overflow:hidden with scrollbar-gutter, and no lock for touch-opened anchored popups | PARTIAL. Method, DropdownMenu and Select done (landed in PR #156, deployed).… | M | overlays |
| [480](backlog/480-re-diff-keyboard-inset-against-base-ui-1-9-0.md) | Re-diff primitives/src/keyboard_inset.rs against Base UI 1.9.0 | PARTLY LANDED 2026-10-28 (lane keyboard-inset-480; device check pending). Two 1.6.0 -&gt; 1.9.0… | M | overlays |
| [481](backlog/481-state-attributes-one-helper-emits-data-state-and-presence.md) | State attributes: one helper emits data-state and Base UI presence attributes | IN PROGRESS (2026-10-29). The presence part is MERGED in PR #156 (7d50e068), DEPLOYED in 1ea333fa.… | M | primitives |
| [486](backlog/486-code-graph-explorer-tools-codegraph.md) | Code graph explorer: SCIP-derived graph with a granularity slider (MentalGear/code-analyser) | MOVED to its own repository, MentalGear/code-analyser (2026-11-19, the owner's request), and still… | S-M for the minimal scope; the rest is… | tooling |
| [488](backlog/488-bug-combobox-in-rtl-does-not-show-its-list.md) | Bug: Combobox in RTL does not show its list | Does not reproduce (2026-11-07, lane/combobox-rtl-488, debug SSG build on main f38662dc). The… | S | overlays |
| [493](backlog/493-timing-cases-run-alone-on-a-quiet-machine.md) | Timing cases run alone, on a quiet machine: the @timing tag and the timing pass | The construction is MERGED in PR #160 (8edeb5f1) and DEPLOYED in 1ea333fa: the tag, the pass, the… | M | playwright |
| [494](backlog/494-re-enable-the-timing-cases-after-the-rust-port.md) | Re-enable the @timing cases after the Rust port | BACKLOG, triggered: when the JavaScript plan's port rows are done (row 434 with rows 444-466, final… | S-M | playwright |
| [496](backlog/496-incremental-gate-target.md) | Measure incremental compilation for the main loop's gate target | APPROVED (owner 2026-11-05: item 2 of the build and test-suite review), measure first. Runs when no… | S | tooling |
| [504](backlog/504-server-rendered-textarea-shows-no-value.md) | A server-rendered Textarea shows no value: the JS-off page and the hydrated first frame hold an empty field | BACKLOG. Found by the first-paint fix lane (row 468's section "First paint of a controlled… | S | textarea |
| [505](backlog/505-js-lit-counts-lines-not-bytes.md) | The JS volume ratchets measure text, so a reformat or a shorter name passes for less JavaScript | PARTLY ADDRESSED, the construction itself still BACKLOG. Of the two instances found 2026-11-07, one… | S | tooling |
| [507](backlog/507-codegraph-comment-analysis-findings.md) | Code analyzer -&gt; comment analysis: a standing backlog for what the tool's metrics turn up | OPEN, STANDING. Owner-requested 2026-11-11: run the comment analysis and record what can be learned… | S per pass (a read of the Comments tab… | tooling |
| [508](backlog/508-decision-kernel-proof.md) | Proof: a behaviour's Rust decide runs in the page as a wasm kernel, inside an event's dispatch | KERNEL (2026-11-12, lane decision-kernel-proof). All five pass lines hold: the fixture's Rust… | S | primitives |
| [509](backlog/509-rust-decision-contract.md) | The Rust decision contract: one decide per behaviour, the decision kernel as a committed artefact, and the gates | LANDED 2026-11-14 in one batch with row 446, under the owner's grant of the same day. Items 1 to 12… | L (inferred: was M; the review adds… | primitives |
| [510](backlog/510-spec-selector-component-edges.md) | The spec selector has no component-to-component edge: a Button change selects none of its consumers' specs | LANDED in PR #175 (2026-11-12): the selector reads the component use graph from the sources. The… | S (one helper module of about 170… | tests |
| [513](backlog/513-release-suite-reuse-across-spec-only-changes.md) | A spec-only fix after a red release suite re-runs the whole suite: reuse the results the changed files cannot affect | LANDED 2026-11-14 (approved by the owner the same day). It serves the owner's standing goal… | M (inferred): the key derivation, the… | tests |
| [514](backlog/514-the-per-row-mounted-handle-has-no-owner.md) | The per-row `mounted` handle has no unconditional owner: keep it with a true reason, or replace it | BACKLOG. Trigger: the focus-write witness on a real set_focus site (row 446, open item), which… | S for the decision and the allow row.… | primitives |
| [515](backlog/515-order-contract-consumers-the-find-in-page-port-and-the-gesture-epoch.md) | Order contract consumers: the find-in-page (beforematch) port, the gesture epoch and the contract details row 447 leaves unbuilt | Depends on row 447 (landed 2026-11-14). Not started. | M (inferred) | primitives |
| [517](backlog/517-chart-tooltip-on-the-tooltip-layer.md) | Chart tooltips are confined to the chart box and get pushed around in small charts: build them on the Tooltip's content layer with a point anchor | APPROVED 2026-11-14. The tooltip escapes the chart box by default, hides on scroll where it cannot… | M (inferred). | primitives |
| [518](backlog/518-suite-site-key-from-the-build-inputs.md) | An edit to a gate script, a rule file or CLAUDE.md re-runs the whole release suite: the site key covers the tree minus four prefixes, not the build's inputs | BACKLOG. Take it when a batch pays a full run for a change no build reads. | M (inferred). | tests |
| [523](backlog/523-edge-and-floating-close-mid-entry-under-a-keyframe.md) | Sheet, Drawer and the modal Popover still enter with a keyframe: a close in the middle of that entry cancels it and the exit keyframe starts from the fully open pose | BACKLOG (found 2026-11-15). Not started. Small; it belongs with the HoverSurface / anchored-panel… | S. | overlays |
| [524](backlog/524-whole-page-axe-scan-never-checks-color-contrast.md) | A whole-page axe scan never checks color-contrast: axe 4.10.2 cannot parse an oklch colour with a `none` channel, so the rule comes back incomplete with no passes and no violations | BACKLOG (found 2026-11-15). Not started. Small; a test-side row. | S. | tests |
| [525](backlog/525-dioxus-0-8-readiness-ledger.md) | Dioxus 0.8 readiness: the ledger of what the 0.8 alphas change for this repository, with the row or construction each item lands in | BACKLOG (checked 2026-11-15). Research-gated: nothing is taken until 0.8 is stable. 0.7.10 is not… | S (the ledger); the migration is sized… | build |
| [526](backlog/526-lane-browser-runs-wait-for-the-whole-release-suite.md) | A lane's browser run waits for the whole release suite: the suite yields between its chunks to one bounded lane run | BACKLOG (found 2026-11-15). Not started. The owner's call: it changes the release-suite procedure… | M: the yield point in run-suite.sh, the… | tests |
| [527](backlog/527-gallery-cards-move-by-their-content-visibility-estimate.md) | Gallery cards move by their content-visibility estimate when a script scrolls one into view | BACKLOG (found 2026-11-15). Not started. The owner's call: tests already settle the cards, so this… | S: the measured table and its writer… | components |
| [528](backlog/528-hoversurface-tooltip-and-hovercard-as-one-surface.md) | HoverSurface: Tooltip and HoverCard as one root, trigger and content, configured by one struct | APPROVED 2026-11-14 (owner: "I approve your recommendation for generalizing the components and… | M: one new module… | overlays |
| [535](backlog/535-lightbox-fly-in-from-the-clicked-item.md) | The dialog family gets a lightbox fly-in: the clicked item grows into the modal's media and shrinks back, proven on the photo wall | BUILT for the modal Dialog, the part the Lightbox's version 1 uses; the rest of the dialog family… | M (inferred): four S to M parts. | primitives |

<!-- END GENERATED -->
