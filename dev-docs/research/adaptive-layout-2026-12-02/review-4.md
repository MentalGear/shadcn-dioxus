# Independent review 4: how to evaluate whether the design is optimal

Report of the same Fable reviewer, 2026-12-02, as delivered. It could read only the round-4 design note and the web.
The owner's brief: evaluate the best ways to check whether we truly found the optimal approach. The programme is
merged into `design.md` §9, with the main loop's notes on running it in this container (§9.4).

## 1. What "optimal" means here

The claim splits into three layers. Only the first can be proven.

**Layer 1: optimal inside the constraint class (provable).** Let K be the constraints: the head is shown (U1),
minimums hold (U4), a resize changes no state and more space never removes a view (U5), everything hidden is reachable
(U3), and the decision is a set of size thresholds computable from server-known state (P1, P3). The claim is:

- **Complete:** every decision function satisfying K is an order plus variants. Nothing in K is inexpressible.
- **Maximal:** for a given order, no function satisfying K shows more than the longest fitting prefix.
- **Faithful:** the emitted rules compute exactly `arrange`.

**Layer 2: K is the right class (empirical only).** Three things are assumptions, not theorems:

- Nestedness is what users need.
- The summon order is a good proxy for U2. The proofs hold per state and say nothing about which order is best.
- The platform behaves as §5 hopes.

**Layer 3: taste.** The names, the variant vocabulary (`Under`, `Rail`, `Compact`), the tie-breaks, the history and
overlay-back policies. These get an owner decision, not evidence.

## 2. Methods

| Part | Best method | Cost | Shows | Does not show |
|---|---|---|---|---|
| Complete, maximal, nested under variants, summon-stable, cascade equals argmax, pruning exact, root fit implies inner fit | Hand proofs, one page each, checked by a reviewer who did not write them | Half a day | The spec is internally optimal | That the code matches the spec, or that K is right |
| Code matches spec | Exhaustive check against a brute-force oracle | 1-2 days, CI minutes | `arrange` and the rule writer are correct on every small case | Anything about large n, or about K |
| K is right | Corpus of real apps | 2-3 days | Whether mature apps obey nestedness and fit the API | Whether users prefer it |
| Cost of strictness | Head-to-head against an unconstrained optimum | 1 day (reuses the oracle) | How much space the strict prefix wastes, and how often | Whether the waste matters to users |
| Nestedness as a need | User study | 1-2 weeks | The performance cost of swaps in this layout class | Generality |
| Blind spots | Fresh reviewers | Hours | Designs and counterexamples we did not think of | Optimality (absence of findings is weak evidence) |
| Platform | The §5 spikes | 1-2 days | Whether the evaluator and geometry work per engine | Anything about the decision model |

Three choices within these:

- **No Lean, no Kani.** The mathematics is small and the risk is the Rust drifting from it. Kani is a bounded checker:
  results are sound only if all unwinding assertions pass, and bounds on loops bound the input size
  ([Kani soundness](https://model-checking.github.io/kani/soundness.html),
  [loop contracts](https://model-checking.github.io/kani/reference/experimental/loop-contracts.html)). That is the
  same guarantee the exhaustive check gives, at higher cost.
- **The oracle must be independent.** It is written from the definition in Layer 1 (enumerate every subset and
  variant assignment, filter by K, pick the preferred), by an agent that has not seen `arrange`. Scope: every tree up
  to 5 views and 3 nesting levels, minimums from {1, 2, 3}, up to 2 variants on up to 3 views, every depth, flag set
  and summon permutation, every integer (W, H) up to the total plus one. The assumption that small cases expose most
  defects is from memory, uncited.
- **The corpus measures behaviour, not opinion.** ReverseORC's method is to sample a UI at several sizes and detect
  how its layout specification changes between them ([paper](https://arxiv.org/abs/2202.11523)). Seven of the eleven
  apps run in a browser (Gmail, Outlook, Slack, VS Code, Figma, Notion, Linear), so a Playwright sweep can record
  which regions are visible at each size. Apple Mail, Xcode and Finder need manual coding from screenshots; the
  dashboard is ours.

**The user study is not worth running first.** The existing evidence (stability "dramatically outperforms
reflowing", [Scarr et al. CHI 2013](https://prism.ucalgary.ca/items/002efab2-3e14-4ee7-b7e3-6a3f79fae67f/full),
abstract only) already favours nestedness. A study only changes the decision if the head-to-head shows material
waste, because only then is there a real trade between stability and space. The minimal design if it is triggered:
within-subject, 12-16 participants, nested versus swapping-optimal, a find-and-act task across window snaps between
three sizes, measuring time to the first correct action after each resize, errors and stated preference. Simulated
users are not evidence.

## 3. Countering the anchoring

I am disqualified from judging the result. Three rounds of my reports shaped the roots, the proofs and the
vocabulary, and the main loop has the same history.

- **Judgement is moved to artefacts:** an executable counterexample against the oracle, or a pre-registered number.
  No finding is accepted or dismissed on my reading or the main loop's.
- **Criteria are written before any step runs** (step 1), so a result cannot be reinterpreted afterwards.
- **Fresh reviewers get staged information.**

| Reviewer | Given | Withheld | Task |
|---|---|---|---|
| Blind designers (3, from at least two model families; one human designer if available) | §1 of the note (the problem) and the renderer list | The roots, the construction, the word "nestedness", the names, all reviews, the round history | Design the best construction from scratch |
| Solver advocate (1) | The problem and P1-P4 only | U5, the order, all reviews | Build the strongest weighted or solved design that still paints correctly first |
| Red team (1) | The full note and the oracle | The reviews and round history | Produce a (tree, state, size sequence) where the behaviour is wrong; only executable cases count |

- The blind designs are compared with ours only after they are complete, and the corpus results are shown to nobody
  before they finish.
- A caveat I cannot remove: models share training data, so three model reviewers are less independent than they look.
  A human with adaptive-layout experience is the most valuable unanchored reviewer.

## 4. The programme, in order

Cheapest and most able to overturn come first.

| # | Step | Pass criterion | Cost | What overturns the design |
|---|---|---|---|---|
| 1 | Pre-register: the Layer 1 definition, the oracle spec, and every threshold below | The owner signs it | 1 hour | n/a |
| 2 | Platform spikes (§5 items 1 and 2, first paint with script off, per engine) | Chrome, Firefox, Safari: scroll kept, hidden view out of focus and the accessibility tree, correct first paint | 1-2 days | First paint cannot be made correct with container queries: the web evaluator falls. A failed `visibility: hidden` changes only the geometry |
| 3 | Hand proofs of the seven statements | An independent checker finds no gap | Half a day | A K-satisfying behaviour that no order plus variants expresses, or a non-nested case under variants |
| 4 | Oracle and exhaustive check of `arrange` and of the emitted rules (through a small cascade interpreter), plus a three-engine Playwright sample | Zero disagreements | 1-2 days | A disagreement that traces to the spec, not the code |
| 5 | Blind designs and the solver advocate | Each differing idea is either expressible in ours or loses on steps 6-7 | Hours | A design that passes steps 2 and 6 with fewer concepts, or expresses more |
| 6 | Corpus: sample 11 apps; code each resize event as "adds", "removes", "swaps" or "changes representation"; then write each app in the API | At least 9 of 11 expressible exactly or with a documented deviation; swaps that are not representation changes in at most 2 apps | 2-3 days | Mature apps swap view sets deliberately and often: U5 is a default, not a need, and the opt-in table reopens |
| 7 | Head-to-head: against the unconstrained exhaustive optimum (most views shown), measure the share of the usable width range where it shows strictly more, on the corpus specs and on random trees; repeat after adding one compact variant per large view | Median wasted band at most 10 % of the range after variants; no corpus app above 20 % | 1 day | Bands that no reasonable variant closes |
| 8 | Red team with the oracle | No executable counterexample survives, or each one is fixed and re-run from step 3 | Hours | A counterexample that needs a new concept, not a fix |
| 9 | User study, **only if step 7 fails** | Nested is no slower and not less preferred | 1-2 weeks | Swapping-optimal is faster or clearly preferred |
| 10 | Port the email client (row B) | The three deciders and `scroll_memory.rs` are deleted; none of the four failure modes in §1 can be reproduced | Row B's own cost | The port needs an escape hatch outside the API |

**What the programme can and cannot deliver.** Steps 3 and 4 prove optimality inside K. Steps 5-8 can refute the
choice of K but can never prove it; passing them means "no better design was found by independent attempts, and real
apps fit". That is the strongest claim available for a design problem, and the note should state it in those words.

**Unverified in this report:** the browser-automation feasibility for each named app (logins, canvas rendering in
Figma), and the small-scope assumption behind the bounds in step 4.
