---
id: 371
title: "Dependency evaluation: keep, feature-gate, replace, lift or drop (rule of 2026-10-23)"
status: "PARTLY APPLIED, OPEN (2026-11-11). Unparked by the owner 2026-10-24; the dependency review's…"
size: "S each outcome"
area: build
updated: 2026-11-11
---

# Row 371: Dependency evaluation: keep, feature-gate, replace, lift or drop

## Item

Apply the owner's dependency rule (2026-10-23) to every dependency a user's `dx components add` compiles, and decide per dependency: keep, feature-gate, replace, lift or drop.

## Status / trigger

**PARTLY APPLIED, OPEN (2026-11-11).** Unparked by the owner 2026-10-24; the dependency review's proposals are settled (D6 exceptions 2026-11-07); the construction half's first slice is built and enforced (the register and its gate, 2026-11-07/11, below), with a networked refresh, the transitive/wasm-size budgets and the `lifted-from:` cross-check still to build. Inventory done; each outcome goes to the owner before it is applied.

**Applied 2026-10-25 (owner-approved, branch `lane/row-371-dep-trims`):** (1) `palette` with `default-features = false, features = ["std"]`; (2) `time` without `macros` (the 10 library `date!` defaults are `const` dates in `primitives/src/calendar/mod.rs`; `macros` moved to primitives' `[dev-dependencies]`; `preview` keeps its own `macros`); (3) `cargo install ... --locked` in every copy of the install line (README, `cli/README.md`, `templates/starter/README.md`, `cli/Cargo.toml`, `preview/src/main.rs` which renders the docs pages; `scripts/check-registry-url.sh` requires it in `cli/README.md`); (4) version floors equal to the lock in `primitives/Cargo.toml` (`tokio` 1.52.3 both entries, `serde` 1.0.228, `gloo-timers` 0.3.0) and rule 7 of `scripts/check-cargo-dep-versions.sh`, which fails when a registry-sourced `[dependencies]` or `[target.*.dependencies]` entry of primitives has a floor other than the lock version. **Deferred by the owner 2026-10-25:** the `dioxus-icons` lift (outcome 3), done 2026-11-06 (lane icons-371b, below). Open: outcome 4 (`gloo-timers` replace) and the construction half's remaining gap (above).

**P4 applied 2026-11-06 (lane `lane/stylelint-371d`, owner's decision on the C23 failure):** `stylelint-config-idiomatic-order` is lifted to `preview/stylelint-idiomatic-order.yaml` (its property-order list, MIT notice and `lifted-from:` header at the top) and `preview/.stylelintrc.json` extends it; the package is removed from `preview/package.json` and the lock (one `pnpm install`). Proof: the resolved stylelint config for a component sheet and the stylelint output over `src/`, `assets/` and `primitives/src/` are identical before and after (exit 0, no findings either way), and a positive control still reports the property-order violation. The lift is a YAML file, not the `index.js`, because a hand-written `.js` file would raise the JS count of `check-js-volume.sh`. Record: [`dev-docs/supply-chain/README.md`](../supply-chain/README.md), Decisions recorded. P1, P2, P3, P5 to P10 unchanged.

**Re-review against C23, 2026-11-06 (awaiting the owner):** every direct dependency (25 Rust names, 9 npm packages, `dx`; 35 entries) checked against D1-D6 in [`dev-docs/research/dependency-review-2026-11-06.md`](../research/dependency-review-2026-11-06.md). Proposed outcomes: 25 keep unchanged, 5 keep with a small change (`dioxus` default-feature trim, 146 -> 130 wasm tree lines; `pulldown-cmark` build-dependency exact pin; `syn` `extra-traits`; `clap` features; `gloo-timers` keep or replace), 2 keep under a D6 exception (`dioxus-code`, `@axe-core/playwright` MPL-2.0), 2 lift (`dioxus-icons` 12 glyphs; `stylelint-config-idiomatic-order` 96 lines, P4 applied 2026-11-06), 1 replace (`dioxus-i18n`, D1 until 2026-11-11 and D3). Nothing applied. GitHub was unreachable, so stars and `archived` are unverified and D3 used the downloads stand-in.

**P10 done (`dioxus-i18n` replaced, lane i18n-371c):** `dioxus-i18n` and `unic-langid` are out of `preview/Cargo.toml` and `Cargo.lock` (137 lock lines: fluent, fluent-bundle, intl-memoizer, unic-langid and their tails). Preview-only, so no installable component or `registry-install-smoke` is affected. The two `internationalized` demos used only: message lookup by key, the active locale as a signal, a locale switch, and the `en-US` fallback; no interpolation, no plurals. `preview/src/i18n/mod.rs` now holds the lookup (`tid(key)`, `use_locale_root()`, flat `key = value` reader over the same `*.ftl` files, fallback `en-US` then the key) with 5 unit tests; the call sites keep their shape (`tid!(&k)` became `tid(&k)`). Verifier specs to run: the calendar and date-picker `internationalized` demo specs (locale picker, `lang` attribute, localized weekday/month names, placeholders `D/M/Y`).

**Applied 2026-11-06 (owner: decide by construction what C23 decides), branch `lane/deps-371a`:** P1 `dioxus` without default features at the workspace (`primitives`: `lib` + `launch`; `preview`: also `devtools`, `logger`, `router`; wasm closure of `dioxus-primitives --features web` 146 -> 131, native 202 -> 175; the starter keeps the defaults because `dx serve` needs `devtools`), P5 exact `pulldown-cmark` build-dependency, P6 `syn` without `extra-traits`, P7 `clap` trimmed (CLI closure 37 -> 30, 76 lock lines removed by cargo). Proof: the three clippy arms, `test` and `test-server` and `--fast`, in the research doc's last sections. **P3 evaluated, not implemented:** no highlighter replaces `dioxus-code` with a small diff (`syntect` + `two-face` pass D1-D5, but the code-view layer is a 400-600 line rewrite); the owner decides between a D6 exception, that rewrite, or no highlighting. Still awaiting the owner: P2, P3, P4, P8, P9, P10.

**D6 exceptions granted by the owner 2026-11-07:** `@axe-core/playwright` (MPL-2.0, dev-only, never distributed; review 2027-11-07) and `dioxus-code` (docs site only; ends 2027-05-05, when D2 can pass). Recorded in [`dev-docs/supply-chain/README.md`](../supply-chain/README.md), Decisions recorded. With P1, P2, P4, P5, P6, P7 and P10 applied and P8 kept, every proposal of the 2026-11-06 review is settled.

**Measured 2026-10-25** (`cargo tree -p dioxus-primitives --target wasm32-unknown-unknown --no-default-features --features "web[ calendar| color-picker]" -e normal,build --prefix none --locked | sort -u | wc -l`; unique lines, so a crate in two versions counts twice): `web` 146 -> 146, `web calendar` 152 -> 151 (`time-macros` gone), `web color-picker` 160 -> 150 (phf, phf_generator, phf_macros, phf_shared, rand, rand_core, siphasher and three more). Proof the trims build: `scripts/check-primitives-features.sh` OK (no features, each feature alone, `web`, all), `cargo check` of the calendar and color-picker features for wasm32 and native, and the primitives `--lib` tests (1068 passed).

**For users (not changed here):** the `calendar` and `date_picker` `component.json` list `time` `0.3.47` without `macros`; the installed files, `docs.md` and `variants` (excluded from the install) do not use `date!`, so nothing the install ships needs it. An app that wrote `date!(...)` for `Calendar` props relied on `dioxus-primitives` switching `time`'s `macros` on through feature unification and now adds `features = ["macros"]` to its own `time`, or builds dates with `Date::from_calendar_date`. If that should be said on the calendar docs page, it is a docs change for the owner to approve.

**P2 done (lane icons-371b):** the glyphs the shipped `component.rs` files draw (19, not 12: arrow-down, arrow-up, arrow-up-down, badge-check, check, chevron-down, chevron-left, chevron-right, chevron-up, chevrons-up-down, copy, ellipsis, grip-vertical, loader-circle, minus, panel-left, search, trending-up, x) are one installable component, `preview/src/components/icons` (a `glyph!` per icon, an `Extra` catalog row, a docs page and a gallery demo), with the Lucide ISC notice, the Feather MIT notice for the ten glyphs derived from it, and a `lifted-from: dioxus-icons@0.1.0` line. The 28 components import `crate::components::icons::*`; `scripts/gen-component-manifests.sh` rewrote their manifests (`dioxus-icons` gone from every `cargoDependencies`, `icons` added to `componentDependencies`). `check-cargo-dep-versions.sh` now fails any component that lists `dioxus-icons`. `preview` keeps `dioxus-icons` for the site's own glyphs and the demos. The self-test of `check-component-manifests.sh` mutated `accordion`'s icons pin; it now mutates `calendar`'s `time` pin.

**Owner question answered, 2026-11-11: no shipped component still uses `dioxus-icons`.** P2 (above) already moved
every shipped component off it; `check-cargo-dep-versions.sh` enforces that no component's manifest lists it again.
A central icon library already exists (`preview/src/components/icons/`) and is in active use. The open part was
`preview`'s own demo code: of the roughly 85 Lucide names its demos import from `dioxus-icons`, 14 duplicate a glyph
the central library already has (`ArrowUp`, `BadgeCheck`, `Check`, `ChevronDown`, `ChevronLeft`, `ChevronRight`,
`ChevronUp`, `Copy`, `Ellipsis`, `GripVertical`, `Minus`, `Search`, `TrendingUp`, `X`; confirmed byte-identical SVG
path data against the vendored `dioxus-icons` 0.1.0 source, so the swap changes no pixel), across 115 demo files,
mostly `TrendingUp` in every chart demo and `ChevronLeft`/`ChevronRight` in every carousel demo. Those are moved to
`crate::components::icons::*` (lanes `icons-carousel-371c`, `icons-charts-371c`, `icons-rest-371c`), closing the
duplication. **Still open, the owner's call:** the other ~70 names are decorative, demo-only icons with no central
equivalent (`Brain`, `ThumbsUp`, `Bold`/`Italic`/`Underline`, `Bell`, ...). D2 and D3 still fail for `dioxus-icons`
in `preview`'s own manifest with no exception recorded. Two ways to close that: (a) a dated D6 exception for
`dioxus-icons` as the demo site's own dependency (never shipped to a user), matching the `dioxus-code`/`axe-core`
pattern; or (b) lift the remaining ~70 glyphs into the central library too and drop the dependency from `preview`
entirely (more licence-notice volume to maintain, no loss to developers either way: "If `dioxus-icons` is replaced
by the lifted glyphs, the full `dioxus-icons` set stays available to developers as an opt-in" below still holds).

Owner notes for when it is picked up:

- If `dioxus-icons` is replaced by the lifted glyphs, the full `dioxus-icons` set stays available to developers as an opt-in.
- Scope: SECURITY covers everything that builds or touches the project (the whole workspace lock, the docs site, build scripts, dev tooling, the CLI); only the PERFORMANCE budgets (crate count, compile time, wasm bytes) are measured on the closure users compile.
- Vendoring (`cargo vendor`) was assessed and is not adopted: vendored code would need the same security checks, and `Cargo.lock` checksums with crates.io's immutable versions already pin the exact bytes, `cargo vet diff` reviews each update without copying source, a yanked version still builds from the lock, and crates.io deletes only malware (which a vendored copy would keep). Lift only where it protects users, and scan lifted code like a dependency (`lifted-from: crate@version`, advisory match, `unsafe` and licence checks).
- Documented: the repository's whole supply-chain approach (scope, threat model, the controls table with every item of this row's construction half marked `planned`, how to adopt it elsewhere) is [`dev-docs/supply-chain/README.md`](../supply-chain/README.md); its drift gate is `scripts/check-supply-chain-doc.sh`. When a planned control from this row lands, flip its row there to `enforced` (the gate turns red until you do).
- Construction half: the scanner research and an independent review of these criteria in [`dev-docs/research/dependency-scanners.md`](../research/dependency-scanners.md) (cargo-deny now, cargo-vet second, a pinned advisory db, gate the whole closure, shrink-only ratchets, `lifted-from:` headers, a schema-checked register).

Research and every measured fact: [`dev-docs/research/dependency-evaluation.md`](../research/dependency-evaluation.md); re-runnable with `scripts/dep-report.sh [--network]`. Follows row 217 (does not redo it).

## Size

S each outcome

## Detail

The rule: a dependency qualifies when (1) security (code risk and channel risk, weighed by reach against trust), (2) cost (compile time, crate count, wasm bytes) or (3) small stable low-risk slice; veto for time zones, colour science, parsers and the framework. Outcome ladder, cheapest and most reversible first: drop > feature-gate > pin exactly > replace (std / web-sys / browser API) > lift > keep. Blast radius is counted per crate in the research doc.

**Proposed outcomes (1, 2 applied 2026-10-25; 3 deferred by the owner; 4 and 5 open):**

1. `palette`: `default-features = false, features = ["std"]`. The default `named_from_str` pulls phf, phf_generator, phf_macros, phf_shared, rand, rand_core and siphasher (7 crates, 1 proc-macro) for string colour names we never parse. Drop rung. Unbuilt estimate for ColorPicker users: 12 -> about 5 extra crates.
2. `time`: keep (veto), but `macros` is used only for 10 non-test `date!` defaults; use const `Date::from_calendar_date`, make `macros` a dev-dependency, drop `time-macros` (1 proc-macro) from users' trees.
3. `dioxus-icons` (30 of 83 components): its `build.rs` runs `lazy-js-bundle` in the user's build and compiles 25 MB of icon source for 12 glyphs. Replace rung: lift the 12 Lucide SVGs (ISC) into our own `icons.rs`. Reach out of proportion to trust.
4. `gloo-timers`: optional replace by a ~15-line `setTimeout` future (-1 crate on wasm); low value, owner's call.
5. Keep: dioxus, dioxus-attributes, tracing, serde, tokio (native), time, pulldown-cmark (parser veto, exact pin, re-open on each 0.13.x), the JS tooling.

**Not measured (see the doc, section 6):** wasm bytes per crate (the batch-10 build is debug and stripped, no sizing tool installed), compile-time deltas, complete RustSec advisory lists (`cargo-audit` absent, rustsec.org blocked), real `unsafe` counts (`cargo-geiger` absent). The trims are read from manifests and must be built and gated before anyone promises them.

**Construction half, first slice built 2026-11-07 (lane dep-register-371):** `dev-docs/dependency-register.tsv` (33 rows: every registry dependency of every `Cargo.toml` including the two detached crates, every `package.json`, and `dx`; outcome, reach class, scope, resolved version, evidence date, D6 exception end date; seeded from the 2026-11-06 review) and `scripts/check-dependency-register.sh` (engine `scripts/dependency-register.py`; offline, `cargo tree`/`cargo metadata` with `--offline --locked`, about 8 s). It fails on a declared dependency with no row, a row nothing declares, a version that differs from the lock or the pnpm lock, a malformed row, an expired exception, and a new `build.rs` or proc-macro in a user's install closure. The closure check is a shrink-only ratchet, `dev-docs/dependency-register.closure.tsv` (47 crates): `cargo tree -e normal,build` of `dioxus-primitives --all-features` on wasm32 and the host plus each registry crate a `component.json` names, kinds from `cargo metadata` (`custom-build` targets) and the tree's `(proc-macro)` mark; a crate or kind not in the file is red, a listed one that left the closure is red, `--closure-update` rewrites it. It covers what cargo resolves for the lock, not features a user's own app adds, and a bump of an already-listed crate does not trip it. Proof: green on the tree; red on a removed row, a ghost row, a wrong pin, an expired exception (`DEP_REGISTER_TODAY=2027-06-01`), a planted `itoa` in `cli/Cargo.toml`, a baseline line removed and a ghost baseline line; `--self-test` covers the same classes on fixtures. **Registered 2026-11-11** (`check-dependency-register` is in
`scripts/run-gates.sh`'s gate list, after `check-cargo-locks`; `dev-docs/supply-chain/README.md`'s C23 row moved from
manual to `run-gates` / enforced, 14 enforced / 3 manual / 6 planned). Still open: a networked refresh for the
advisory and licence checks, the transitive-crate and wasm-size budgets, and the `lifted-from:` header cross-check --
the three items the paragraph above this one used to propose as a whole register; they are the register's remaining
gap now that the register itself is built and enforced.

**Wasm-size baseline handed over by row 532 (2026-11-27).** Row 532 builds the CSS and hydration budgets and leaves the wasm-size budget here. The shipped `preview_bg-*.wasm` of a no-base-path release SSG build of `ec49661` is 20,634,335 B raw, 5,734,053 B at `gzip -9` and 3,480,255 B at brotli q11 (node zlib, `BROTLI_PARAM_LGWIN` 24). Command, from the build's `dx/preview/release/web/public/assets/`: `wc -c < preview_bg-*.wasm; gzip -9 -c preview_bg-*.wasm | wc -c; node -e 'const z=require("zlib"),b=require("fs").readFileSync(process.argv[1]);console.log(z.brotliCompressSync(b,{params:{[z.constants.BROTLI_PARAM_QUALITY]:11,[z.constants.BROTLI_PARAM_LGWIN]:24,[z.constants.BROTLI_PARAM_SIZE_HINT]:b.length}}).length)' preview_bg-*.wasm`. The budget fits the same two-half construction as `scripts/check-output-budgets.sh` (a static half per commit, the measurement on the release site the deploy keeps), as a third table.
