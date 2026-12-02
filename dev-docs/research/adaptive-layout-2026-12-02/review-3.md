# Independent review 3: the summon order, variants, and the solver question

Report of the same Fable reviewer, 2026-12-02, as delivered. It could read only the round-3 design note and the web.
The owner's brief: check the main loop's correction to the order, and investigate the best approach to view
prioritisation when a single order is not enough, solvers included. The main loop accepted it whole and added one
rule (the next level's placeholder ranks last); see `design.md` §3.1, §3.2 and §6a.

## Verdict

The order alone is the peak for *which* views show; no solver is warranted. Two changes are needed: the §3.1 merge has
two defects, and `Under` should be generalised into per-view *variants*, enumerated exhaustively at render time.
Non-nested view sets should be refused.

## 1. The §3.1 correction

The aim is right: pure recency was wrong on a stack, and the scroll-the-list scenario proves it. The mechanism as
written has two defects.

**Defect A: an aux can outrank its own anchor.** The path chain's address time is "the time of the last path change",
so an inspector opened after it merges *ahead of the message*. At 30rem the prefix is [inspector] (18rem fits), and
rule 3 then forces the message `Shown` as well: 46rem in a 30rem box. This contradicts the note's own definition that
an aux never stands alone.

**Defect B: one shared time for the whole path chain breaks the stability claim.** Take a width that fits three views,
showing message, list and inspector (opened after the last navigation). The user clicks another message in the list.
The path-change time updates, every ancestor now outranks the inspector, and the screen swaps the inspector for the
mailboxes. The user summoned nothing.

**The fix, one rule:** the order is the *most-recently-summoned-first linear extension of the dependency order*.

- Dependency order (fixed): a deeper level precedes a shallower one; an anchor precedes its aux. An aux whose anchor
  is not on the path is not in the order.
- Each view has its own time, set only when it is **summoned** (its level is selected into, or its aux is opened).
  Interacting with a shown view sets nothing.
- At each step, take the most recently summoned view whose predecessors are already taken.

Consequences:

- The scroll-the-list scenario cannot arise: scrolling is not a summon.
- Stability becomes trivial instead of a theorem: only a summon changes the order.
- I checked the alternative ("interaction updates the time, constrained by dependency") and it does *not* preserve
  stability: raising a shown view's time releases its dependants earlier, and they can overtake a shown view.

## 2. Settling §6a

### Is nestedness a real user need?

It is a well-supported inference, not a measured result.

- Scarr, Cockburn, Gutwin and Malacria (CHI 2013) compared a spatially stable presentation with a reflowing one and
  report that stability "dramatically outperforms reflowing"
  ([abstract](https://prism.ucalgary.ca/items/002efab2-3e14-4ee7-b7e3-6a3f79fae67f/full)). I read only the abstract;
  the task was item finding, not pane layouts.
- Work on adaptive menus finds that moving items costs spatial stability
  ([Findlater et al. 2009](https://www.cs.ubc.ca/labs/edapt/papers/findlater2009.pdf)) and that unpredictable
  adaptation can impair performance and satisfaction against a static menu
  ([Findlater and Gajos 2009](https://kgajos.seas.harvard.edu/papers/AIMag09-AUIs.pdf)). One counterpoint from the
  same line: reorganising pays off more on small screens
  ([UBC thesis abstract](https://circle.ubc.ca/handle/2429/11622), truncated).
- I found **no study of views swapping during a window resize**. Change blindness I did not search; treat it as
  unverified.

The evidence supports "things should not move or vanish unprompted". Nestedness of the view set is the weakest rule
that honours it during a resize. That makes it a strong default; the question is whether anything real needs to waive
it. Section 3 argues nothing in §6a does.

### Solver survey

| Approach | Expressiveness gained | Cost | Offline, compiles to rules? |
|---|---|---|---|
| ORC layouts (CHI 2019) | Alternatives jointly with sizes, soft constraints | Not real-time; the authors advise precomputing and caching "for typical screen sizes" ([paper](https://arxiv.org/pdf/1912.07827)) | Only by sampling sizes: approximate thresholds |
| ORCSolver (CHI 2020) | Same, by branch and bound | "Near-interactive"; the earlier approach took almost 2 s for 30 widgets ([paper](https://arxiv.org/abs/2002.09925v1)) | Same. Built for tens of widgets (toolbar flow), not 3-8 views |
| ReverseORC (CHI 2021) | None; infers a spec from samples | n/a | A test method. Unverified this round |
| GRIDS / mixed-integer programming | Arbitrary weighted objectives | Needs a MIP solver; design-time | Offline only; not shippable in wasm. Unverified this round |
| Cassowary with edit variables | Continuous sizes, drag | Cheap | Cannot choose a set (no disjunction). CSS grid already does the sizes |
| Constraint programming / SAT | Everything | A heavy build dependency | Yes, but equals exhaustive search at this n |
| **Exhaustive search, small n** | Everything discrete | Microseconds | **Yes, exactly** |

**The compile step needs no interval geometry.** Every candidate arrangement has a requirement (w, h), so its
feasible region is an up-set. Emit one rule per candidate, `(width >= w) and (height >= h)`, sorted by ascending
preference. The cascade's "last match wins" is then the argmax over feasible candidates. Drop any candidate that a
more-preferred one dominates (requirement no larger in both dimensions). This is exact in two dimensions.

So for 3-8 views, every solver in the table collapses to enumeration plus a sort. Solvers earn their cost only beyond
roughly 10 items or for continuous joint sizing; that is the toolbar-overflow problem, which the note already files
separately.

### Table size

- **Order plus variants (my construction):** n views, u of them with 2 variants: at most n × 2^u rules before
  pruning. n = 4, u = 1: 8. n = 8, u = 3: 64. Open flags do not multiply the table, because the style is rendered for
  the current state; they only change n.
- **Fully non-nested weighted choice:** 2^n subsets × variants. n = 8, u = 3: 2,048 candidates before pruning; after
  dominance pruning my estimate is tens (not measured).
- **A static sheet for all states** (to avoid the per-state style): depths × 2^flags × orderings of the open aux
  views. n = 8 with 3 flags is about 5 × 8 × 6 = 240 states × 64 rules, roughly 15,000 rules. That confirms the
  per-state style is the right call.
- **Cost on a state change:** at most about 64 requirement evaluations of O(n) each, then replacing one small style
  element. The browser's re-parse and query re-evaluation I expect to be negligible but have not measured.

### Does joint size-and-set choice matter?

No. Sizes influence the set only through feasibility, and feasibility is a threshold.

- "Keep the editor at least 60 % wide before showing the terminal" is a proportional minimum. The set's requirement
  becomes max(sum of minimums, terminal minimum / 0.4): still one number per candidate.
- "Prefer both at a comfortable size, else one larger" is a variant with a larger minimum.
- Once the set is chosen, sizes are continuous and monotone in space. CSS grid (`minmax` plus shares) is the size
  solver, and its owner is the platform.

## 3. The one construction: one order of views, variants per view, enumerated

**Keep** the single order (as fixed in section 1) and strict prefix for the view set. **Generalise** `Under` into
*variants*: a view or a group may declare ordered alternative representations, each with its own requirement.

```rust
View { level: 0, min: 14.rem(), variant: Rail { min: 4.rem() } }        // full, else a rail
View { aux: inspector_open, about: 2, min: 18.rem(), variant: Under }   // beside, else under
LayoutRow { variant: Compact(summary) , .. }                            // the group, else one summary view
View { level: 1, min: 20.rem(), min_share: 0.6 }                        // proportional minimum
```

**Decision.**

1. k = the longest prefix for which *some* variant assignment fits (W, H).
2. Among the fitting assignments for that k, the lexicographically most preferred wins.
3. Everything else is as in §3.2.

**Why this is the peak, not a compromise.**

- If the view set must be nested, the shown sets form a chain and the order is forced. That proof stands.
- "Some assignment fits" is a union of up-sets, so the view set stays nested by construction whatever the variants
  are.
- Each §6a reservation reduces to it:
  1. "A and B, or C alone, never A with C": C is the compact variant of the group {A, B}. The same thing is shown in
     another form; the set does not swap.
  2. Weighted trade-offs: "60 % first" is `min_share`. "Two small before one large" is either an order, or a smaller
     variant of the large view.
  3. Joint sizes: not needed (above).
  4. User docking: the tree is model state and `arrange` already takes it as input; the per-state style covers it.
     The drag interface is a separate component.
  5. The cap on `Under`: replace "u <= 2" with a **rule budget after pruning** (I propose 64), which measures the
     real cost.

**Evaluators.** Unchanged in kind: the candidates sorted by preference, one rule each, the cascade as argmax. Blitz
runs the same enumeration with the resolved size.

**Refused, loudly:** an arrangement in which more space removes a view. There is no opt-in solved mode. It would add a
second decision procedure whose only new capability is the one behaviour the evidence argues against.

**Residue.**

- A variant can *regress* as space grows: at 600px the sidebar is full and alone; at 700px it becomes a rail so the
  list can join. The view set is nested, the representation is not. Property test: within a fixed view set, the
  assignment's preference rank never falls as space grows. The regress at the moment a view joins is accepted and
  should be shown in the demo.
- A variant switch relocates content (beside to under), which is exactly what the spatial-stability evidence
  penalises. Keep variants few; consider a lint above two per view.
- The rule budget, and the unmeasured cost of style replacement on a state change.
- The pruning's correctness: test the compiled rules against direct `arrange` by sampling.
- An open aux that cannot fit blocks every view after it (the strict prefix). This is inherent to nestedness and must
  be documented, with the app's toggle visible.

**Strongest argument against.** Strictness wastes space at intermediate sizes. When the second-ranked view does not
fit, nothing after it shows, even if two smaller views would. A designer with hand-tuned breakpoints would fill that
width, and a weighted solver would too. My answer is that the gap is closed by giving the large view a smaller
variant, which keeps the set nested; but that asks the author to design a compact form where a solver would simply
have swapped. If the owner sees real screens where no compact form exists and the wasted band is wide, that is the
evidence that would reopen the opt-in table, and the compile step above shows it would cost little to add later.
