# Adaptive layout and component completeness: research of 2026-12-02

Research for the owner's request of 2026-12-02. It has two parts:

1. Evaluate how complete the component library is against current UI frameworks (Apple's and others), including an
   Image primitive with a blurred preview.
2. Handle adaptive layout globally (an email app with three columns on a desktop that becomes a navigable stack on a
   phone; horizontal, vertical and mixed arrangements), with the best solution by construction.

Nothing here is built. The status of each document is in its header.

| Document | What it is |
|---|---|
| [`design.md`](./design.md) | **The layout design note, round 4**: the irreducible roots, the construction (`Layout`, `LayoutRow`, `LayoutColumn`, `View`, `ViewBack`, `arrange`), the residue, the solver question settled, the names, the rows it would file and the evaluation programme (§9). Awaiting the owner's approval. |
| [`component-completeness-plan.md`](./component-completeness-plan.md) | The first plan: an inventory of the 86 components, the gaps found, the Image primitive's design, and the evaluation method. The full plan is revised after the layout design is approved (owner 2026-12-02); the text compositor is still to be added. |
| [`prior-work.md`](./prior-work.md) | The research lane's report on prior work: Cassowary, the Auckland Layout Model, ORC, ORCSolver, ReverseORC, GRIDS, Apple, Android Material 3, Flutter, WinUI, Ionic, CSS container queries, Every Layout, react-resizable-panels. |
| [`review-1.md`](./review-1.md) | Independent review 1, of the window-over-a-path proposal: generalises it to a tree of splits. |
| [`review-2.md`](./review-2.md) | Independent review 2, of the tree of splits: reduces the roots to an irreducible set and derives one global order. |
| [`review-3.md`](./review-3.md) | Independent review 3: fixes the order (summon times within the dependency order), introduces variants, and settles the solver question. |
| [`review-4.md`](./review-4.md) | Independent review 4: the programme for evaluating whether the design is optimal. |

## Method

- The main loop took the problem apart and wrote each proposal.
- A Sonnet research lane collected the prior work.
- Each review was by one Fable reviewer. It was allowed to read only the proposal (from round 2, only the design
  note), plus the web, and never the rest of the repository.
- The main loop checked each review against the code and accepted, corrected or rejected each point. The design note
  says which, for example the correction in `design.md` §3.1.
- Review 4 notes that this reviewer and the main loop are now anchored on the design. Its programme (`design.md` §9)
  moves the remaining judgement to fresh, staged reviewers and executable checks.

The reports are kept as delivered: they are the evidence the design note cites. Their claims are the reviewers' own,
each with its URL or marked unverified.
