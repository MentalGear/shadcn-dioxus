---
id: 542
title: "One generated item table of the workspace, read by the gates; handler decisions as pure outcome functions"
status: "BACKLOG, steps 1-3 approved by the owner 2026-11-19; step 4 (one scanner) approved 2026-12-01. The…"
size: "S-M for the table and the first gate; S…"
area: tooling
updated: 2026-12-01
---

# Row 542: one generated item table of the workspace

## Item

Three steps, approved by the owner 2026-11-19 (steps 1 and 2: "yes for 1 and 2"; step 3: "ok"):

1. **The item table.** A `syn` binary in the existing workspace member `scripts/attr-spread-collision-checker` (it already
   parses Rust and `rsx!` and produces the public-API snapshot) writes one table of every function in the workspace: path,
   span, kind (component, hook, pure, effectful, unknown), length, `cfg`, and whether a unit test reaches it. The table is
   generated on each run and never committed, so it cannot drift. Gates read it.
2. **Handler decisions as pure outcome functions.** The branching decisions inside hooks and `rsx!` handlers move into pure
   functions that return an outcome value, and the handler applies it. The pattern exists: `KeyOutcome`
   (`QuestionnaireState::key_down`), `DateSegmentEffect` (`date_segment_key_effects`), `ReorderCommand` (`command_for_key`).
   The two calendar keyboard handlers go first: they duplicate each other (`RangeCalendar`'s `onkeydown`, about 60 lines,
   and `calendar/single.rs`) and only `horizontal_day_step` (`calendar/dates.rs:235`) has a unit test.

3. **The code graph explorer reads the table.** Approved after the table passes its proof; nothing of it is built. The
   construction is the section below.

4. **One scanner** (owner 2026-12-01, with the design of rows 551-554). The props tables that `preview/build.rs`
   generates and `check-props-docs` read the item table; the separate `scripts/props-scan` binary goes. Two `syn`
   scanners of the same code are two owners of one fact (the principle in [`decisions.md`](../decisions.md)). The
   component list of row [553](./553-docs-output-one-composer-html-markdown-and-llms-txt.md) (the site navigation
   and `llms.txt`) is read from the table as well.

## Status / trigger

BACKLOG, steps 1-3 approved by the owner 2026-11-19; step 4 (one scanner) approved 2026-12-01. The step 2 remainder
and step 4 come before the ports (`STATUS.md`, step 1). **The first lane is on main (PR #203, the batch of 2026-11-27; owner "Ok")**: step 1 and the
long-function count, below. Step 2 follows the table's proof; step 3 and the other gates are built after it; none of
them is started. The table's UNKNOWN share is 4.38 % (target 2 %, kill line 10 %; "Missed target (c)" below).

**What the first lane built.**
- `scripts/attr-spread-collision-checker/src/bin/item-table.rs`: a `syn` binary in the existing member (no dependency
  added) that parses every `.rs` file of every workspace member regardless of `cfg`, follows `mod` declarations to carry a
  module's `cfg` and test status into its file, and writes one TSV row per function with a body: crate, file, span,
  length, kind (component, hook, pure, effectful, unknown, test), path, `cfg`, the `cfg` predicates inside the body
  and the tokens that made it effectful. It is generated on every run and never committed. The census rules are read from
  the token stream, `rsx!` bodies included. The "a unit test reaches it" column is not built: it needs call resolution
  through types, which the row does not describe.
- `scripts/check-fn-length.sh`: the first gate. It counts the non-component functions over 70 lines per crate
  (primitives 17, cli 4, decision-kernel 0) through `scripts/lib/ratchet.py`; its baseline
  `scripts/check-fn-length.baseline.tsv` holds the counts, not names. `long_fns` joins `GRANT_COLUMNS` in
  `scripts/lib/rows.py`. `--self-test` plants a long non-component function in a scratch copy and expects red.
- `scripts/attr-spread-collision-checker/fixtures/item-table-hand-verdicts.tsv`: the 60 hand-read functions and the 17
  long ones; the unit test `the_table_agrees_with_the_hand_read_functions` holds the table equal to them.

**Proof, measured 2026-11-27 on `ec49661`.** It reproduces 17 (primitives) and 5 (cli); it agrees with the 60 hand-read
functions on 60 of 60 and with the 17 long ones on 17 of 17; it lists `sleep.rs`'s `gloo_timers` call (kind effectful,
`browser:gloo_timers`, body `cfg` `target_family = "wasm"`); a run over 3,954 functions in 7 crates takes 1.6 s; UNKNOWN is
1 of 3,954 (0.03 %). The agreement follows four refinements read off the hand-read functions (a call through a parameter
name is not a call of a crate function; a struct counts as reactive by its own field types, not through another struct; a
`Debug` or `Display` method is not effectful for its receiver; structs and generics are scoped per crate), so the 60 are
no longer an independent sample. The table also counts preview (15) and the checker's own member (4) over 70 lines;
the gate holds the three crates of row 533.

**Purity fails closed (2026-11-27, after an independent verification of 60 fresh functions found 56 in agreement and
three that overstated purity).** The table's pure column is no longer "no effect token found": a function is `pure` only
when every call site of its body resolves to a pure function of the workspace or to an allow-listed std item, and any
call the classifier cannot resolve (any path form, a method on a receiver of unknown type, a call through a closure,
parameter or field, a macro outside the allow-listed data and format macros) makes it `unknown`. Receivers take the
type their declaration gives them (the paragraph "Receiver typing" below); a struct is reactive
when any field names a reactive handle or a reactive struct of the crate, a `Callback` field alone does not count (calling
it is the effect and is seen where it happens). `.clone()` follows its receiver's type: a hand-written `impl Clone` takes
its own verdict, a derived, std or handle clone is pure, and an untyped `.clone()` is pure only when every hand-written
`impl Clone` of the workspace is pure. The classifier's module doc states the rules. Measured on this tree: the three
verified overstatements are `effectful`; zero overstatements on the fixture's 77 hand verdicts (69 agree, the other 8 are
`unknown`; 60 agreed before the receiver typing below) and on the verifier's 60 (56 agree when measured); the long-function
counts do not rise (primitives 17, cli 4); a run takes about 2 s.

**Receiver typing.** The table types a receiver from declarations only, never by inference, and a receiver without a type
keeps the by-name rule above. A receiver has a type when it is `self`; a field chain from `self` or from a typed value
(the struct's declared field types); a parameter or a `let x: T`; a binding of a call (`let x = f(..)`, `Type::f(..)`,
`a.f(..)`: the callee's declared return type, `Self` read as the impl's type, an `impl Iterator` return a std iterator);
a struct literal; a member of a tuple; an element of a `Vec`, slice or array; a `const` or `static`; the value inside an
`Option` or `Result` (`?`, `unwrap`, a `Some(x)` or `Ok(x)` pattern of a typed scrutinee); the item of a `for` loop or an
iterator closure over a typed collection; or the result of a comparison. The head of the declared type decides which
methods are candidates: a std collection or `Option` keeps its own std methods, and only `Box`, `Rc`, `Arc`, `Cow`, `Ref`
and `RefMut` pass the lookup on to their argument. No type is assumed for a generic parameter, an alias, an associated
type, a `dyn`, an `impl` other than a std iterator, a type that implements `Deref`, or a name bound twice in one scope (a
binding lasts from its `let` to the end of its block, arm or closure). A default method of a trait is a candidate for the
types that implement the trait and a blanket impl for every type. `Clone` joins `Debug` and `Display` as an inert trait:
copying a handle reads nothing, so a hand-written `clone` of a reactive struct is judged by its body. External crates
enter by name only through `EXTERNAL_METHODS` and `EXTERNAL_PATHS` in the tool, each entry with the type family that makes
it a pure read or construction (syn and proc_macro2 accessors, `serde_json::Value` reads, `chrono` and `palette` values,
`std::path::Path` string operations, `fmt` builders, dioxus event data; an external name that is effectful for every type
that carries it is listed as effectful), and the workspace's `attributes!` and `asset!`
are data macros whose arguments are walked. A name no list holds stays `unknown`. `ITEM_TABLE_WHY=<path substring>` prints how each call site of the matching functions
resolved.

**Missed target (c), measured 2026-11-29 after the receiver typing, the effectful external names and the four soundness
rules below.** UNKNOWN is 178 of 4,060 functions (4.38 %) against the 2 % target (kill line 10 %); it was 323 of 4,027
(8.02 %) on the same tree before. Per crate, before and after: primitives 9.76 % to 5.24 % (188 to 101), cli 15.18 % to
4.46 % (17 to 5), preview 1.98 % to 0.66 % (36 to 12), decision-kernel 24.32 % to 8.11 % (9 to 3), test-harness 33.33 % to
0 %, dioxus-attributes 66.67 % (2 of 3, unchanged), the checker's own member 53.03 % to 33.33 % (70 to 55). Without the
checker's member, which is both measured and changed here, it is 253 of 3,895 (6.50 %) to 123 of 3,895 (3.16 %). The target
is not met. Causes of the 178, by the roots of each function's unknown callees (a function can have several roots;
contagion through an unknown callee is followed to its roots):
- 71 reach a mixed callee set on a receiver without a declared type, 54 of them directly: a method name that a std type and
  an effectful crate type share (`get`, `is_empty`, `step`, `key`, `end`, `take`, `clear`, and `flag`, which the signal
  impls of `state_attrs` make mixed for the generic `presence` family), on a value that comes out of a `match` or `if` arm,
  an operator, a closure result or an untyped closure parameter. About 29 are the checker's own `syn` visitors.
- 63 reach a call through a closure or function-pointer parameter, 31 of them directly. The callee is whatever the caller
  passes, so the function is as pure as its argument and the table does not say; a closure literal's own calls are counted
  at the function that contains it.
- 32 reach an external item no list holds (17 directly): `peek` and `borrow` (an iterator's and a `Borrow`'s are pure, a
  signal's and a `RefCell`'s are not), `for_each_branch`, `is_likely_event`, `is_static` (`dioxus_rsx`), the `dioxus_code`
  constructors, `Route::static_routes`, and the `site!` macro of `bridge/behaviours.rs`.
- 10 reach a call on a trait object or a method whose only candidate is its caller: `selection.rs`'s `eq` and
  `downcast_ref`, `EagerHeadDocument::set_title` and `create_head_component`, `SizeEstimates::evaluate`, `Value::encode`.
Four rules keep a verdict from overstating purity. A function that calls `asset!` is effectful: the macro's value resolves
its path from the environment at run time (`asset` is in `EFFECTFUL_MACROS`, the simplest sound version; a function that
resolves an `Asset` value without the macro is not seen). A method on a receiver whose declared type, `Self` of an impl
included, is a reactive handle (`Signal`, `ReadSignal`, `Memo`, `CopyValue`, `Store`, `Resource` and the like) is a
reactive read whatever the std list says of its name, except `clone`, which copies the handle; the `IntoFlag` impls of
`state_attrs` are effectful and the generic `presence` family over them is unknown. A method call on a `dyn` receiver is
unknown, as is an untyped call whose only candidate is the caller (a std-named method excepted), so a call never resolves
by reaching itself; cloning an `Rc` or `Arc` of a trait object is still pure. `LazyLock`, `LazyCell` and `OnceLock` join
`OnceCell` in `SHARED_MUT`, so a function that reads such a static is effectful, and `write!` and `writeln!` are pure
only when the destination is typed `Formatter`, `String` or `Vec`. An external name that is effectful for every type that
carries it is settled, not unknown: `exists`, `is_dir`, `is_file`, `get_or_init` and `dioxus_ssr::render_element` are
`effectful`. Closing the first two classes needs the type of a closure's result, of an operator and of a generic call, which
is type inference, and a decision on whether a function that takes a callable is judged by its body or by its argument;
the third needs one reasoned entry per name. The planned purity gate (gate 2) applies only to declared core
modules, where an UNKNOWN function must be resolved (split, or its callee typed) before the module can be declared. The
fixture test asserts no disagreement other than `unknown`, and 75 % agreement.



**Step 2's first case and addition 1 (built 2026-11-28).** `primitives/src/calendar/keys.rs` holds the keyboard decision of
`Calendar` and `RangeCalendar` as one pure function, `calendar_key_outcome(key, shift, KeyGrid, CalendarKind)`, returning a
`CalendarKeyOutcome` (`Ignore`, `Consume`, `ClearFocus`, `MoveFocus { view_date, focus }`, `ResetSelection`; its
`prevents_default()` says whether the handler cancels the key). The two `onkeydown` handlers read the grid into a `KeyGrid`,
call it and apply the outcome (`apply_key_outcome` in `single.rs`); `RangeCalendar` adds only the hover of the focused date
and the selection reset. The two handlers differed in exactly two places, both kept behind `CalendarKind`: the range
calendar moves from the highlighted range's end the anchor is not on while a range is being picked, and `Escape` resets the
selection there and is ignored in the single calendar. Eleven native unit tests (no `VirtualDom`) cover every key, RTL, the
month clamp, the view following the focused date at both ends of the visible months, dates outside the bounds, the end of
time and the range origin. `horizontal_day_step` is gone (its test too; the outcome function resolves the arrow through `Direction::resolve_horizontal`, which `check-direction-keys` requires of the file), and `next_month` in `dates.rs` calls `Month::nth_next(1)` instead of `Month::next()`, the same value:
the table resolves a bare `.next()` by name and reads it as `WeekdaySetIter::next`, which made every caller `unknown`.
Addition 1: `scripts/check-core-purity.core.tsv` lists the declared core modules (`keys.rs` first) and
`scripts/check-core-purity.sh` fails, naming the function and the table's reason column, when a non-test function in one is
not `pure`; the list has no exception column (a function that cannot be pure moves out of the module), and `--self-test` adds a
Signal read, a runtime call and a hook to a scratch copy and expects red by name. The kill condition (a quarter of step-2
functions needing an exception) is not met: 0 of 5 functions of the first module needed one.

## Size

S-M for the table and the first gate; S per handler for step 2. An estimate from the note, nothing built.

## Detail

**What it takes over.** The function-length gate of [row 533](./533-tigerstyle-slice-kernel-and-function-length.md) (the
per-crate shrink-only count, primitives 17 and cli 4) and the `syn` checker of
[row 537](./537-rust-shape-gates-are-text-patterns-and-have-bypasses.md) (the Rust-shape gates that are text patterns) are
consumers of this table and are built here, once. Row 533 keeps the kernel lints, the assertions, the const assertions and
the `dx_input` cap; row 537 keeps `check-history-comments`, which reads prose, and the CI-freeze note.

**The gates that read the table, in order.**
1. The long-function count (row 533's gate), per crate, shrink-only, through `scripts/lib/ratchet.py`.
2. A purity gate on declared core modules (a TSV, shrink-only for exceptions): `chart/engine`, `virtual/layout`,
   `data_view`, `date_picker/segment`, `questionnaire/model`, `state_attrs` are already pure.
3. Shrink-only counts of handler lines (1,685 today) and of hooks no unit test reaches.
4. The two text-pattern gates of row 537 (`check-self-subscribing-effects`, `check-hooks-in-closures`) re-expressed over the
   table.

**First lane, proof and kill condition.** Step 1 alone for primitives and cli, plus the long-function count on it.
- **Proof:** it reproduces 17 and 5; it agrees with the 60 hand-read functions on at least 57 of 60 and with the 17 long
  ones on 17 of 17; it lists `sleep.rs`'s `gloo_timers` call (behind `cfg(target_family = "wasm")`, absent from the SCIP
  graph); it runs in under 10 s warm on the workspace; UNKNOWN stays under 2 % of functions.
- **Kill:** if it needs type inference to classify (UNKNOWN above 10 %), or runs above 60 s, stop at row 533's count.

**The census that motivates it (measured 2026-11-19 on `b7b83ed`; method in the note).** A stdlib token scanner over
non-test Rust, a signal read counted as effectful.
- 54.1 % of non-component functions in primitives are pure, by a scanner whose measured error is 5 of 60 hand-read
  functions, all understating purity (a name collision, one `Debug` impl); the share is a lower bound.
- 3,342 lines of hooks and 1,685 lines of event handlers are reachable only through a `VirtualDom` or Playwright; 9 of 147
  hook names appear in any unit test.
- 136 of 657 body lines in 12 components read whole (21 %) are a decision that could be a pure function.
- 10 of the 17 long non-component functions in primitives are already pure, which is why the length count alone does
  little for the pure-core question.

**Residue.** There is no type information: purity is a token policy, and reading a signal counts as effectful, so a
context method that only reads stays shell. A call through a trait or a closure parameter can stay UNKNOWN. The runtime
type panics (row 536) and the overlay memory growth (row 534) are untouched. The 136-line figure rests on 12 components
and may not generalise. The purity gate guards modules, not single functions inside mixed files.

Source: [`research/functional-core-and-graph-ssot-2026-11-19.md`](../research/functional-core-and-graph-ssot-2026-11-19.md),
sections 3 to 5. That note orders the work as four steps (table, gates, shell rule, analyser); this row's steps 1 and 2 are
the note's steps 1 and 3, its step 2 (the gates) is the gate half taken over from rows 533 and 537 above, and step 3 here is
the note's step 4.

## Two additions, approved 2026-11-27

From [the 2026-11-20 evaluation](../research/vine-egraphs-sea-of-nodes-on-row-542-2026-11-20.md), section 5; the owner
approved filing them in this row on 2026-11-27 ("Ok"). Nothing of either is built.

1. **Outcome functions live in declared core modules (with step 2, no new code).** Each pure outcome function step 2
   extracts goes into a module listed in gate 2's core TSV, so gate 2 holds it to the census rule: no reactive type, no
   runtime call. That is the "no handle, no effect" idea of Vine made checkable with what this row already builds.
   - **Trigger:** the first step-2 lane (the calendar handlers).
   - **First step:** the calendar decision goes to a core module beside `horizontal_day_step`, and gate 2 lists it.
   - **Proof:** gate 2 turns red on a fixture that adds a `Signal` read to that module.
   - **Kill:** if more than a quarter of the step-2 functions need an exception in the TSV, the rule is wrong for this
     code; keep the count only.
2. **A shrink-only count of cross-file duplicates, read from the same run (after the table passes its proof).** The
   checker hashes token windows of the bodies it already parses (exact mode, 120 tokens, the method of the evaluation's
   section 2) and a gate holds the number of cross-file pairs shrink-only through `scripts/lib/ratchet.py`, beside gates
   1-4.
   - **Trigger:** met by the measurement: 9 exact cross-file pairs, among them the menu-layer block and the calendar
     key handlers.
   - **First step:** one lane, size S.
   - **Proof:** it reports the three named pairs (the calendar key handlers, the menu-layer block of
     `dropdown_menu.rs` and `context_menu.rs`, Tooltip and HoverCard); a hand read of 20 reported pairs finds at least
     15 real copies; it adds under 1 s to the table's run.
   - **Kill:** fewer than 15 of 20 real, or the count is blocked by `rsx!` boilerplate twice in a month; then it stays a
     report.

**Residue of the additions.** Purity through trait calls stays UNKNOWN; choosing the shared abstraction for a found
duplicate stays a design call; typed questions stay with SCIP and clippy (step 3).

## Step 3, approved: the code graph explorer reads the table

Approved by the owner 2026-11-19 ("ok"), on the condition that it is built after the item table passes its first-lane
proof. The tool half is in `MentalGear/code-analyser`, a separate repository this session could only read. The explorer
(`MentalGear/code-analyser`) takes its edges from one `rust-analyzer scip` index. It finds items itself with regular expressions
(`comment_metrics.py:40-44`: `_PUB_ITEM = re.compile(r"^\s*pub\s+(?:(?:async|unsafe|const)\s+)*(fn|struct|enum|trait|const|static|type|mod)\s+(\w+)")`
and `_ANY_ITEM = re.compile(...)`). It drops the index's occurrence ranges when it builds the graph (`build_graph.py:40-45`:
the occurrence loop reads field 2, the symbol, and field 3, the roles, and keeps `d['occ'].append((sym,roles))`; the range
field is never read).

**The construction put forward, instead of "the analyser reads a second graph": each fact comes from the source that can
know it.**
- **Type-resolved facts stay with the compiler index.** The explorer keeps the occurrence ranges it drops today. That
  gives per-function allocation call counts that tell a `String::clone` from an `Rc::clone` (the index holds 752
  `format!`, 412 `String::clone`, 319 `Vec::clone` and 46 `Rc::clone` occurrences, each with file and line), so row 486's
  decision stands as written.
- **Syntactic facts come from this repo's item table.** Length, kind, `cfg` and reachability by a unit test reach the
  explorer through the project config it already loads (`.codegraph/project.py` already supplies the comment tokenizer),
  replacing the explorer's own regular-expression item scan: one derivation fewer than today, not one more. The table
  contributes no edges, so two graphs cannot disagree.

**Value.** The explorer would show per function what the gates enforce, and rank functions by typed allocation calls. It
stays a dev tool and the gates carry the enforcement, so the value is moderate. It is worth doing only after the table has
passed its first-lane proof. **Effort:** S in `MentalGear/code-analyser`, S here for the project hook (estimates).

**Row 486.** [Row 486](./486-code-graph-explorer-tools-codegraph.md), line 83, reads "rust-analyzer is the
one analysis source. crabmap, Crabviz and every other young or little-used tool are out". By its wording that rules out
young third-party analysis tools; the owner approved this step in the form above, a table from this repository's own
checker that adds no edges, on 2026-11-19.

**Independent verification of the purity column (2026-11-28).** Two samples drawn after the table was built, neither used
to shape its rules, each hand-read blind to the table's verdicts. First (seed 20261127, 60 functions): 56 of 60 agreed,
under the bar of 57, and 3 functions the table called pure are effectful (`primitives/src/toast.rs:748` through a
`crate::` path call, `primitives/src/date_picker/context.rs:126` and `primitives/src/message_scroller.rs:1028` through a
field's reactive struct); that sample then shaped the fail-closed rule above and is diagnostic only. Second (seed
20261128, 80 functions, 50 of them called pure, weighted to the hard cases): 0 of 50 overstated, 1 conservative
disagreement (`SelectContext::multi`, `primitives/src/select/context.rs:157`, effectful by the reactive-self rule while it
reads a plain field), and all 10 unknown functions decidable by hand: calls through an `impl Fn` parameter (3), a
`.clone()` receiver of a std type behind a field or local (3), cascades from an unknown callee (3), and
`Duration::is_zero` missing from the std allow-list (1). Those causes are the next resolution steps; the long-function
count was confirmed exact by an independent span scan (22 of 22, none missed).

**Addition 2 built (2026-11-28).** `scripts/attr-spread-collision-checker/src/bin/dupes.rs` (a `proc_macro2` token
lexer, the maximal-run method of the 2026-11-20 measurement, exact mode, 80 tokens: at 120 tokens primitives has only
10 cross-file pairs, too few for the 20-pair read) and `scripts/check-duplicates.sh`, a shrink-only count of cross-file
pairs per crate through `scripts/lib/ratchet.py` (column `dup_pairs`; baseline primitives 26, cli and decision-kernel 0),
with `--report`. It reports the calendar key handlers and the context menu and dropdown menu layer block; Tooltip and
HoverCard have no copy left after row 528. A blind independent read of the same 20 pairs (seed 542) found 18 real copies
(16 with two borderline pairs demoted) against the bar of 15, by the rule that a props block counts when it mirrors or
forwards another component's props and is an idiom when it only shares generic fields. The binary runs in about 0.4 s.
Residue: a window made only of generic fields (`attributes`, `children`, `disabled`, `dir`) still counts; the sample is
not 20 independent cases (the calendar pair accounts for four).

