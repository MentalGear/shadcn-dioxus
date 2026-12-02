# Adaptive layout: one `Layout` of `View`s, decided once, from one order

Design note, 2026-12-02. Status: **proposal, round 4, for the owner's approval**. Nothing here is built. It answers the
owner's request of 2026-12-02: handle adaptive layout globally (an email app with three columns on a desktop that
becomes a navigable stack on a phone, and horizontal, vertical and mixed arrangements) with the best solution by
construction.

History of the note:

- **Round 1:** the main loop proposed a window over the navigation path (one row of panes).
- **Review 1** (an independent reviewer that saw only the proposal) generalised it to a tree of splits.
- **Round 2** was this document.
- **Review 2** reduced the roots to an irreducible set and derived one global order. The main loop accepted it, with
  one correction (§3.1, the order of the path's own levels).
- **Review 3** found two defects in that correction and settled the solver question (§6a). Its fixes are merged
  here: the summon order (§3.1) and variants (§3.2).

## 1. The problem as it is in this repository

The email client (`preview/src/dashboard/views/email_client/`) decides "which panes are visible" in three places that
do not know about each other:

1. A Rust flag, `read_open`, which the CSS reads as the class `ec-reading`.
2. Viewport media queries in `email_client.css` (`width <= 900px`, `width <= 720px`).
3. The Sidebar's own Rust viewport signal (`is_mobile`, `MOBILE_BREAKPOINT = 768` in `sidebar/component.rs`).

It also hand-builds per-view scroll memory (`scroll_memory.rs`). Every adaptive screen built this way repeats the four
pieces and can let them disagree:

- a back button while the list is visible
- a selected message with no visible detail
- scroll lost on resize
- a flash of the wrong pane at the first paint

The repository's rules bound the answer:

- Every fact has exactly one owner (decisions.md, 2026-12-01).
- Behaviour is one pure Rust function per decision, the same on every renderer (decisions.md, 2026-11-11).
- Renderers: web (SSG plus hydration), the webviews, and later Blitz, which runs no JavaScript.

## 2. The irreducible roots

Every other statement in this note is derived from these.

**What the user needs**

- **U1. One thing at a time.** The user attends to one thing at a time. It must be shown, and focus must never rest
  where nothing is perceivable.
- **U2. Order of attention.** Other views are worth showing in the order the user last addressed them.
- **U3. Reachable and restorable.** Whatever is not shown is reachable by a predictable action, and returning
  restores the place.
- **U4. A minimum size.** A view below its minimum size is unusable.
- **U5. Resizing says nothing about the app.** Its corollary is *nestedness*: more space never shows less.

**What the platform guarantees**

- **P1. Sizes.** Only the platform knows sizes, only after layout, and never on the server. Before script runs, CSS
  is the only decider.
- **P2. State lives in boxes.** Scroll, focus and form state live in boxes and die with them. `display: none`
  destroys rendering state.
- **P3. Size queries.** A size query conditions only a container's descendants, and costs containment.
- **P4. History.** History is a linear stack with push, replace and pop.

**Who owns what**

- The model owns the selections (the path), the open flags and the address times.
- The code owns the minimums, the roles and the tree.
- The platform owns size, focus and scroll.

**Two derived definitions**

- *The path* is the chain of dependent selections: a view's content is a function of a selection made in another view.
- *An aux view* is a view about another view, its anchor. It never stands alone.

## 3. The construction, derived

### 3.1 Why one total order, and which one

- **Nestedness (U5) forces a single list.** As space grows, the shown sets form a chain. A chain of sets is a total
  order, so any cost function or lattice that honours U5 is a priority list in disguise, and one that does not makes
  views swap as the window grows.
- **The prefix is strict.** Skipping a large view to fit a smaller later one breaks nestedness as soon as the window
  widens.
- **There is one order for the whole tree,** not one per nested group. The requirement of a set of shown views is
  computed bottom-up: a row sums the inline sizes and takes the maximum block size, and a column does the reverse.
  The requirement only grows with the set, so "the longest prefix of one order whose requirement fits (W, H)" is
  exact and greedy, with n evaluations.
- **A global preference is just the order,** so the locality limit of round 2 is gone.

**The order: the most-recently-summoned-first linear extension of the dependency order** (review 3).

- **The dependency order is fixed.**
  - A deeper path level precedes a shallower one, so a stack never shows a level shallower than the open one.
  - An anchor precedes its aux, so an aux never outranks, or stands without, the view it is about.
  - An aux whose anchor is not on the path is not in the order.
  - The next level's placeholder always comes last (main loop's addition: by depth alone it would come first).
- **Each view has its own summon time.** It is set only when the view is *summoned*: its level is selected into, or
  its aux is opened. Interacting with a view that is already shown (scrolling, clicking inside it, focusing it) sets
  nothing.
- **The order is built greedily:** at each step, take the most recently summoned view whose predecessors are all
  taken. Ties go to declaration order.
- **Stable by construction:** only a summon changes the order, so working inside the shown views never rearranges the
  screen.
- **Why not the earlier versions:**
  - Pure recency (review 2) let a scrolled list outrank the open message on a stack.
  - One shared time for the whole path (round 3) had two defects. An inspector opened after the last navigation
    outranked its own message and showed alone. Selecting another message in the list made every ancestor outrank
    the inspector, swapping it for the mailboxes although the user summoned nothing.
  - "Interaction updates the time, within the dependency order" fails too: raising a shown view's time releases its
    dependants earlier, and they can overtake a shown view.

### 3.2 The decision: `arrange(tree, state, (W, H)) -> Arrangement`

1. **The order:** as in §3.1.
2. **Variants.** A view or a group may declare ordered alternative representations, each with its own requirement:
   - beside, else under (`Under`)
   - full, else a rail (`Rail`)
   - a whole group, else one summary view (`Compact`)

   A proportional minimum (`min_share`) also folds into the requirement.
3. **The fit:** k is the longest prefix of the order for which *some* variant assignment fits (W, H). Among the
   fitting assignments for that k, the lexicographically most preferred wins.
   - "Some assignment fits" is a union of up-sets in (W, H), so the view set stays nested whatever the variants are.
4. **Never empty:** the head of the order is always `Shown`, scrolling if it does not fit.
5. **Outside the prefix:**
   - A level view is `Behind`, reached by going up.
   - An aux view is `Overlay` over its anchor (which stays `Shown`) only if it is the head of the order and declares
     `Overlay`. Otherwise it is `Hidden` while still open.

### 3.3 The API

```rust
Layout { axis: Row,                                   // the only decider and the only size container
    View { level: 0, min: 14.rem() }                  // mailboxes
    View { level: 1, min: 20.rem(), view_key: folder }// list
    LayoutColumn {                                    // geometry only; decides nothing
        View { level: 2, min: 28.rem(), min_block: 16.rem(), view_key: message, placeholder: .. }
        View { aux: tools_open, about: 2, min_block: 10.rem(), fallback: Overlay }
    }
    View { aux: inspector_open, about: 2, min: 18.rem(), variant: Under }
}
// More variants: View { level: 0, min: 14.rem(), variant: Rail { min: 4.rem() } }   // full, else a rail
//                LayoutRow { variant: Compact(summary), .. }                       // the group, else one view
//                View { level: 1, min: 20.rem(), min_share: 0.6 }                  // a proportional minimum
ViewBack {}   // only valid inside a View (it reads the View's context); goes up one level
```

- **The types carry the roles.** A `level` view can only be `Behind`. An `aux` view needs `about` (its anchor) and a
  fallback (`Overlay` or `Hidden`), and may declare variants, and takes its open flag from the model. `min` along the axis is required.
  Wrong combinations do not compile.
- **The path** comes from the route (`depth()` on the `Routable`), so it is known when the page is prerendered. A
  `Layout` whose order reads state the build cannot prerender fails loudly at build time.
- **Address times** are session state. They start empty at hydration, so the first order is the route-derived default
  on the server and in the browser alike.
- **Nesting a second `Layout` inside a `View`** is allowed. It is a separate decision with its own order, a seam the
  author chooses.

### 3.4 Evaluators

**Web.** Rust renders one `<style>` per `Layout` for the current state. Prefix k is shown at
`@container <minted-name> (width >= w_k) and (height >= h_k)`.

- **One rule per candidate.** Each candidate arrangement (a prefix with a variant assignment) has a requirement
  (w, h), so its feasible region is an up-set. Rust emits one rule per candidate,
  `(width >= w) and (height >= h)`, sorted by ascending preference. The cascade's "last match wins" is then exactly
  the argmax over the feasible candidates.
- **Pruning.** A candidate that a more preferred one dominates (a requirement no larger in both dimensions) is
  dropped. This is exact in two dimensions.
- **Budget.** At most n × 2^u candidates before pruning (n = 4, u = 1: 8; n = 8, u = 3: 64). Open flags do not
  multiply the table, because the style is rendered for the current state. A rule budget after pruning (64) fails
  loudly. A static sheet for all states would need about 15,000 rules at n = 8, which confirms the per-state style.
- It is re-rendered when the state changes.
- It uses `inline-size` containment when no block minimum is declared, and `size` otherwise; a development assertion
  then requires a definite block size.
- Inner groups are grid tracks `minmax(requirement, share)`, owned by the `Layout`, so fit at the root implies fit
  everywhere.
- No style queries, no custom-property verdict, and no `var()` in queries: the CSSWG allows `var()` there, but
  support is unverified.
- The style element takes a CSP nonce input.
- Its minted name is hydration-stable.
- It precedes the children in document order, for streaming.

**Blitz.** The same `arrange`, called with the root's resolved size.

### 3.5 Geometry

- `Behind` views sit in their anchor's cell at full size with `visibility: hidden`. Box, scroll and state are kept,
  and they leave the tab order and the accessibility tree.
- `display: none` is never used.
- `Overlay` renders through the existing top-layer stack (Sheet, Drawer).
- The user's drag-resized widths (Resizable) share out only the space above the requirements.

### 3.6 Focus

There is one condition: **focus never rests in a view that is not shown.**

- Rust tracks the view that last held focus (`focusin`). In the ResizeObserver callback and after a state change, it
  asks its owner, the platform, whether that view is still visible (`Element.checkVisibility()`, Baseline 2024).
- If the view is no longer visible, focus moves to the head of the order: on a push, into the new top view; on a pop,
  back to the item it came from, recorded per level.
- A push on a wide screen moves nothing, so the user can arrow through the list with three panes visible. A rotation
  moves nothing either.

### 3.7 History

- **A sibling at the same level replaces** the history entry, at every size.
- **Jumping shallower** (changing the mailbox while a message is open) goes back to that depth and then replaces, so
  no forward entry points at a stale path.
- **`ViewBack` means "up"** (go to the parent path):
  - if the previous entry is the parent: `history.back()`
  - otherwise (a deep link): replace with the parent
  - A depth index in `history.state` tells which case it is. The browser's own Back may leave the app; `ViewBack`
    never does.
- **Whether Back dismisses an aux overlay** is a second policy, recorded with the first in decisions.md when approved.
  The proposal is that it does, as for every other overlay in the library.

### 3.8 Motion and gestures

- Push and pop on a stack animate through the approved view-transition primitive (row 549), with the direction taken
  from the change in depth. Until then the change is instant.
- Swipe-back uses the gesture primitive (row 548).
- Reduced motion switches instantly.

## 4. Prior work (verified by the research lane and the reviewers; URLs in [`prior-work.md`](./prior-work.md) and the review reports)

| Source | What it gives this design |
|---|---|
| Cassowary (2001), Auckland Layout Model (2008) | Continuous sizes only; they do not model visibility. Not used. |
| ORC layouts (CHI 2019), ORCSolver (CHI 2020) | Choosing among alternatives (§3.1). Precomputing is the authors' own advice; nestedness reduces the choice to a prefix, so no solver is needed. |
| ReverseORC (CHI 2021) | The test method: sample width × height × state against `arrange`. |
| GRIDS (CHI 2020) | Design-time placement on a grid. Not used. |
| Apple NavigationSplitView | Selection outside the layout, kept through collapse. |
| Android Material 3 adaptive | Priority, history-aware visibility, Levitate (our `Overlay`, at the head only, as Android does), Reflow (our `Under`), the `PopLatest` resize pitfall (avoided in §3.7). |
| WinUI TwoPaneView | Own size; the Tall fallback; `ModeChanged` does not fire on load, so the first paint must be right. |
| Flutter AdaptiveScaffold | Discontinued; slot-per-breakpoint is the anti-pattern. |
| Every Layout | Thresholds from content minimums. An intrinsic CSS switch can change the axis but cannot rank or hide, so it does not replace the order. |
| CSS container queries | The web evaluator. |

## 5. Residue (only a test, a spike or a loud failure covers it)

**Spikes**

1. Per engine, whether `visibility: hidden` keeps inner scroll offsets and removes the view from focus and the
   accessibility tree. This is the first spike.
2. Whether one element can be inline in one arrangement and in the top layer in another. If not, `Overlay` needs a
   second mount point with a state handover.

**Tests**

3. The style text and the DOM change land in one flush (unverified in Dioxus), so no frame paints new state under
   old thresholds.
4. Focus-fixup timing against ResizeObserver, and whether `blur` fires. `document.activeElement` alone is not relied
   on.
5. Web and Blitz evaluators agree, by sampling width × height × state.
6. An on-screen keyboard changing the block size mid-typing.

**Loud failures and lints**

7. The rule budget after pruning (64 candidates). The cost of replacing the style element on a state change is
   unmeasured.
7a. A variant can regress as space grows. At 600px the sidebar is full and alone; at 700px it becomes a rail so the
    list can join. The view set is nested; the representation is not. A property test checks that within a fixed
    view set the assignment's rank never falls as space grows. The regress at the moment a view joins is accepted
    and shown in the demo.
7b. A variant switch relocates content (beside to under), which the spatial-stability evidence penalises. A lint
    flags more than two variants per view.
7c. An open aux that cannot fit blocks every view after it in the order. This is inherent to the strict prefix; it is
    documented, and the app keeps its toggle visible.
7d. The pruned rules must equal direct `arrange`, checked by sampling.
8. A `size` container without a definite block size.
9. A `Layout` whose order reads state that cannot be prerendered.
10. An open-but-`Hidden` aux needs a visible toggle. That is the app's job, so lint for it.

**Integration and platform status**

11. A CSP nonce for the style element.
12. Address recency is lost on reload. The order falls back to the route default, which is a valid order.
13. The depth index in `history.state` must coexist with Dioxus Router's own use of it.
14. Chrome and Firefox status of the 2024 resolution that `container-type` no longer forces layout containment.
    Until then, overlays use the top layer.
15. Whether Blitz wires up Stylo's `@container` rules.

## 6. The strongest argument against it

**One rectangle decides the whole tree.** A subtree cannot adapt to its own box independently of the root. If
something outside the tree's own tracks resizes one group, the thresholds are wrong.

- The answer: the `Layout` owns every track (`minmax` from the requirements), so the root's size determines every
  inner size.
- The price: sub-layouts authored independently, each with its own order, compose only as nested `Layout`s, with
  the locality limit at that seam. It is a seam the author chose, not one the primitive imposes.

**Recency is state the server cannot know.** It is acceptable only because the route-derived default is itself a
valid order, and the two agree at hydration.

## 6a. Reservations: the solver question, settled (review 3)

A single order makes a solver unnecessary only for preferences that are *nested*: more space adds views and never
swaps them.

**Is nestedness a real user need?** It is a well-supported inference, not a measured result.

- Spatially stable presentations "dramatically outperform" reflowing ones in item finding (Scarr, Cockburn, Gutwin,
  Malacria, CHI 2013; abstract read).
- Adaptive menus that move items cost spatial stability and can impair performance against static menus (Findlater
  et al. 2009; Findlater and Gajos 2009). The same line finds reorganising pays off more on small screens.
- No study of views swapping during a window resize was found. Nestedness is the weakest rule that keeps things from
  moving or vanishing unprompted during a resize.

**Solvers** (ORC and ORCSolver, GRIDS / mixed-integer programming, Cassowary with edit variables, constraint
programming):

- For 3 to 8 views, every one of them collapses to exhaustive enumeration plus a sort, which takes microseconds and
  compiles exactly to the rules of §3.4.
- ORCSolver targets tens of widgets (toolbar flow), which is the separately filed overflow problem.
- Cassowary cannot choose a set.
- Joint choice of sizes and set is not needed: sizes affect the set only through feasibility, a threshold per
  candidate (a proportional minimum is still one number). After the set is chosen, CSS grid sizes it; the platform
  owns that.

**Each reservation reduces to the order plus variants:**

1. "A and B, or C alone, never A with C": C is the `Compact` variant of the group {A, B}. The same thing is shown in
   another form; the set does not swap.
2. Weighted trade-offs: "60 % first" is `min_share`. "Two small before one large" is either an order, or a smaller
   variant of the large view.
3. Joint sizes: not needed (above).
4. User docking: the tree becomes model state, which `arrange` already takes as input. The drag interface is a
   separate component.
5. The cap on `Under`: replaced by the rule budget after pruning.

**Refused, loudly:** an arrangement in which more space removes a view. There is no opt-in solved mode: it would add
a second decision procedure whose only new capability is the behaviour the evidence argues against.

**The strongest argument against this refusal:** a strict prefix wastes space at intermediate sizes. When the
second-ranked view does not fit, nothing after it shows, even if two smaller views would; a designer or a weighted
solver would fill that band. The answer is to give the large view a smaller variant, which keeps the set nested, but
it asks the author to design a compact form where a solver would have swapped. What would reopen an opt-in solved
table: real screens with no compact form and a wide wasted band. The compile step of §3.4 already handles any
candidate list, so adding it later costs little.

## 7. Names

- **`Layout`** for the root, the only decider (owner 2026-12-02).
- **`View`** for a leaf (owner 2026-12-02); `view_key` names the content it shows.
- **`ViewBack`** for "up".
- **`LayoutRow` and `LayoutColumn`** for nested groups, which decide nothing. Review 2 proposed `Row` and `Column`;
  bare `Column` clashes with the copied-in `data_table::Column`, so the prefix keeps both importable together.
- **Clashes:**
  - `dioxus_primitives::data_view::View` is renamed to `DerivedView`.
  - Apps often name the component they pass to the router's `#[layout(..)]` attribute `Layout`. The docs say in one
    line that this `Layout` is a component, not that router attribute, and the repo's own route layouts are
    `AppLayout` and `NavigationLayout`.

## 8. Rows this would file

- **A:** `Layout`, `LayoutRow`, `LayoutColumn`, `View`, `ViewBack` and `arrange`, with the style writer and the
  focus and history rules. Proof:
  - property tests: nestedness (more space never shows less), the head is always shown, a resize never changes state,
    and addressing a shown view never changes the shown set
  - a Playwright sweep of width × height × depth × open flags
  - first paint with JavaScript off
  - focus, scroll, back, up-after-deep-link and jump-shallower tests
  - the CSP-nonce case
- **B:** the email client moves onto it. Its three deciders and `scroll_memory.rs` are deleted.
- **C:** the Sidebar's mobile switch moves onto it. `is_mobile` and the 768px signal are deleted.
- **D:** an IDE-style demo that proves the nested groups, `Under`, `Overlay` and the recency order.
- **E:** motion and swipe-back, after rows 549 and 548.
- **F:** rename `data_view::View` to `DerivedView`.

## 9. How to know it is optimal: the evaluation programme (review 4)

### 9.1 What "optimal" means here

The claim has three layers, and only the first can be proven.

1. **Optimal inside the constraint class K (provable).** K is U1, U3, U4, U5, P1 and P3: the head is shown, minimums
   hold, a resize changes no state and never removes a view, everything hidden is reachable, and the decision is a set
   of size thresholds computable from server-known state.
   - *Complete:* every decision function satisfying K is an order plus variants.
   - *Maximal:* for a given order, nothing satisfying K shows more than the longest fitting prefix.
   - *Faithful:* the emitted rules compute exactly `arrange`.
2. **K is the right class (only empirically testable).**
   - Nestedness is what users need.
   - The summon order is a good proxy for U2.
   - The platform behaves as §5 hopes.
3. **Taste (an owner decision, not evidence).** The names, the variant vocabulary, the tie-breaks, and the history and
   overlay-back policies.

### 9.2 Countering the anchoring

The reviewer of rounds 1 to 4 and the main loop are both anchored on this design. So:

- Findings are judged by artefacts (an executable counterexample against the oracle, or a pre-registered number),
  never by their reading.
- Criteria are written before any step runs.
- Fresh reviewers get staged information:
  - **Three blind designers** get §1 and the renderer list only. They do not see the roots, the construction, the
    word "nestedness", the names, the reviews or this history.
  - **A solver advocate** gets the problem and P1 to P4 only, without U5 or the order, and builds the strongest solved
    design that still paints correctly first.
  - **A red team** gets the full note and the oracle, without the reviews, and must produce an executable
    (tree, state, size sequence) that behaves wrongly.
  - Models share training data, so a human designer with adaptive-layout experience is the most valuable unanchored
    reviewer.

### 9.3 The programme, in order (cheapest and most able to overturn first)

| # | Step | Pass criterion | Cost | What overturns the design |
|---|---|---|---|---|
| 1 | Pre-register: the 9.1 definitions, the oracle spec, every threshold below | The owner signs it | 1 h | n/a |
| 2 | Platform spikes (§5 items 1 and 2, first paint with script off) in Chrome, Firefox, Safari | Scroll kept; hidden view out of focus and the accessibility tree; correct first paint | 1–2 days | No correct first paint with container queries: the web evaluator falls. A failed `visibility: hidden` changes only the geometry |
| 3 | Hand proofs of the seven statements: complete, maximal, nested under variants, summon-stable, cascade = argmax, pruning exact, root fit implies inner fit | An independent checker finds no gap | ½ day | A K-satisfying behaviour that no order plus variants expresses |
| 4 | An independent brute-force oracle, written from 9.1 by an agent that has not seen `arrange`. An exhaustive check of `arrange` and of the emitted rules (through a small cascade interpreter): every tree up to 5 views and 3 nesting levels, minimums in {1, 2, 3}, up to 2 variants on up to 3 views, every depth, flag set and summon permutation, every integer (W, H). Plus a three-engine Playwright sample | Zero disagreements | 1–2 days | A disagreement that traces to the spec, not the code |
| 5 | Blind designs and the solver advocate (9.2) | Each differing idea is expressible in ours, or loses on steps 6 and 7 | hours | A design that passes steps 2 and 6 with fewer concepts or more expressiveness |
| 6 | Corpus: Gmail, Outlook, Apple Mail, Slack, VS Code, Xcode, Figma, Finder, Notion, Linear and our dashboard. Code each resize event as adds, removes, swaps or changes representation; then write each app in the API | At least 9 of 11 expressible exactly or with a documented deviation; true swaps in at most 2 apps | 2–3 days | Mature apps deliberately swap view sets: U5 becomes a default, and the opt-in solved table reopens |
| 7 | Head-to-head against the unconstrained exhaustive optimum: the share of the usable width range where it shows strictly more, on the corpus specs and on random trees, repeated after one compact variant per large view | Median wasted band ≤ 10 % after variants; no corpus app above 20 % | 1 day | Bands that no reasonable variant closes |
| 8 | Red team against the oracle | No executable counterexample survives (each one is fixed and re-run from step 3) | hours | A counterexample that needs a new concept, not a fix |
| 9 | User study, only if step 7 fails: within-subject, 12–16 people, nested versus swapping-optimal, find-and-act across window snaps between three sizes | Nested is no slower and not less preferred | 1–2 weeks | Swapping is faster or clearly preferred |
| 10 | Port the email client (row B) | The three deciders and `scroll_memory.rs` are deleted, and none of §1's four failure modes reproduces | row B | The port needs an escape hatch outside the API |

**Not chosen:**

- **Lean and Kani.** The mathematics is small; the risk is the Rust drifting from it. Kani is a bounded checker,
  which gives the same guarantee as step 4 at a higher cost.
- **A user study first.** It changes the decision only if step 7 finds a real trade between stability and space.
  Simulated users are not evidence.

**What it can deliver:**

- Steps 3 and 4 prove optimality inside K.
- Steps 5 to 8 can refute K but never prove it. Passing them means: no better design was found by independent
  attempts, and real apps fit. That is the strongest claim available for a design problem, and the note states it in
  those words.

### 9.4 Main-loop notes on running it here

- **Step 6 and logins.** Gmail, Outlook, Slack, Notion and Linear need a signed-in account. This cloud container has
  none, and signing in with the owner's accounts is the owner's call. Without that, those apps are coded from their
  public help pages and screenshots, which weakens step 6 to behaviour as documented.
  - vscode.dev and Figma's public files can be swept without an account; Figma renders on a canvas, so its regions
    are read from the DOM shell only.
  - Apple Mail, Xcode and Finder are coded from Apple's documentation and screenshots.
- **Step 5's "two model families".** Only Claude models are available here (Fable, Opus, Sonnet, Haiku). Their
  independence is limited, which makes the human reviewer more important.
- **Safari in step 2.** Playwright's WebKit build stands in for Safari in this container. A check on a real Safari
  needs the owner's machine.
