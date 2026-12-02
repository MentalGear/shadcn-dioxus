# Independent review 2: the tree of splits (design note, round 2)

Report of the same Fable reviewer, 2026-12-02, as delivered. It could read only the round-2 design note and the web.
The owner's brief: deconstruct truly to the roots, then find the optimal peak solution by construction. The main loop
accepted the root set, the single global order, the "aux overlays only at the head" rule, the focus rule, the history
holes and the CSP, hydration and atomicity residue. It corrected the pure-recency order (see `design.md` §3.1). Review
3 found a further defect in that correction.

## Verdict

The document is not yet the peak. Three things in it are derived conclusions held as roots, and one of them
(locality, §6) is avoidable without a solver. The single priority list is the right primitive, and I can show why; it
should be one list per tree, not one per nested layout.

## 1. Root audit

| Doc root | Verdict | Reduces to |
|---|---|---|
| 1. Navigation is a path | Consequence | Dependency: a view's content is a function of a selection made in another view. The path is the chain of dependent selections. |
| 2. Choice among alternatives by preference | Consequence | U1, U2, U4 plus nestedness (below). |
| 3. Space is 2-D and nested | Root (platform) | Boxes are rectangles; a row/column tree's requirement is computable bottom-up. |
| 4. Container's own size | Consequence | P1 plus "the outer space belongs to the parent". |
| 5. Size is the only fact Rust cannot know | Root | P1. |
| 6. Hidden is not unmounted | Consequence | P2 plus U3. |
| 7. Focus follows visibility | Consequence, and misstated | U1: focus must never rest somewhere not perceivable. "Or when the path changes" does not follow (see §3). |
| 8. Resize never changes state | Consequence | U5 plus ownership: the platform must not write the model. |

**Irreducible set**

User:

- **U1.** The user attends to one thing at a time; it must be shown and hold focus.
- **U2.** Other views are worth showing in the order the user last addressed them.
- **U3.** Anything not shown must be reachable by a predictable action, and returning restores place.
- **U4.** A view below its minimum size is unusable.
- **U5.** Resizing is not a statement about the app. Its corollary is **nestedness**: more space never shows less.

Platform:

- **P1.** Only the platform knows sizes, only after layout, and never on the server. CSS is the only decider before
  script.
- **P2.** Scroll, focus and form state live in boxes and die with them
  ([web.dev](https://web.dev/articles/content-visibility): `display: none` "destroys its rendering state").
- **P3.** A size query conditions only a container's descendants and costs containment
  ([css-conditional-5](https://www.w3.org/TR/css-conditional-5/)).
- **P4.** History is a linear stack with push, replace and pop.

Ownership:

- Model: selections, open flags, address order.
- Code: minimums, roles, the tree.
- Platform: size, focus, scroll.

Two facts are missing from the document: the address order (U2), and what an aux view is: a view *about* another view
(its anchor), which therefore never stands alone.

## 2. Rebuild, and where it differs

**Why a list.** Nestedness says the shown sets form a chain as space grows. A chain of sets is a total order on views.
So any lattice or cost function that honours U5 is a priority list in disguise, and one that does not makes views swap
as the window grows. Strict prefix (no skipping) also follows: skipping a large view to fit a smaller later one breaks
nestedness when the window widens. This settles the first half of the §4.2 challenge: the list is right. An intrinsic
CSS-only mechanism (the Every Layout wrap trick) can switch an axis but cannot rank or hide, so it does not replace it.

**Why one list per tree.** The requirement of a set S of shown views in a row/column tree is computed bottom-up: a row
sums inline and takes the max block; a column does the reverse. It is monotone in S. So "the longest prefix of one
global order whose requirement fits (W, H)" is exact, greedy, and needs n evaluations. On the web each prefix k is one
rule on the root container: `(width >= w_k) and (height >= h_k)`. The rule count is linear in the number of views in
the whole tree. If each track is `minmax(requirement, share)`, fit at the root implies fit everywhere.

Differences from the document; the derived one wins in each:

| Topic | Document | Derived |
|---|---|---|
| Order | Per layout; fixed rank classes | One per tree; address order |
| Locality (§6) | Accepted limit | Gone: a global preference is just the order |
| Containers | One per layout, minted names | One, on the root; nested groups are geometry only |
| Aux outside the prefix | Takes its fallback | Overlay only when it is the head of the order; otherwise Hidden while still open |
| Focus | Moves on hide or on path change | Moves only on hide |

## 3. Attacks

**§4.2 order.** The open question dissolves. The order is "most recently addressed first", where interacting with a
view addresses it; ties and deep links fall back to nearness to the focus, then declaration order.

- An inspector opened after the last navigation outranks the ancestors; one left open while the user clicked in the
  list does not. No special rule is needed.
- Stability holds by construction: moving a view that is already in the prefix to the front does not change the
  prefix *set*. So interacting with a shown view never rearranges the screen; only summoning an unshown one does.
- Defect that survives from round 1: "an aux child outside the prefix takes its fallback" still turns an inline
  inspector into a sheet when the user merely narrows the window. Overlay must require that the aux is the head of the
  order. Then it shows over its anchor, which stays `Shown` beneath it.
- "Never empty" applies to level views only. An aux at the head shows with its anchor (beside, under, or over it).

**§4.3 per-state `<style>`.** Sound in principle, with four holes:

- **CSP.** An inline `<style>` needs `'unsafe-inline'`, a nonce or a hash
  ([MDN style-src](https://developer.mozilla.org/docs/Web/HTTP/Headers/Content-Security-Policy/style-src)). A library
  that requires this breaks strict-CSP apps. The style writer needs a nonce input, and this belongs in the residue.
- **Hydration.** The style text must be identical on server and client. Address recency is session state, so it must
  start empty at hydration and the order must then equal the route-derived default. The minted name must be
  hydration-stable.
- **Atomicity.** The style text and the DOM change must land in one flush, or one frame paints the new state under
  the old thresholds. Unverified for Dioxus; test it.
- **Streaming.** The style must precede the layout's children in document order.
- A fully static sheet with thresholds as `var()` in the query is not available: the CSSWG resolved to allow `var()`
  in container queries, but the prose is still being clarified and I found no support data
  ([2025 issue](https://lists.w3.org/Archives/Public/public-css-archive/2025Mar/0803.html)). The per-state style
  stays.

**§4.5 focus.**

- "A push focuses the new top view" breaks keyboard use on a wide screen: arrowing through the list with three panes
  visible throws focus into the message on every selection. One condition suffices: *focus never rests in a view that
  is not shown*. A push on a stack hides the list, so focus moves; on a desktop it does not.
- Read one fact, not "each child's computed visibility": whether the view that last held focus (tracked by `focusin`)
  is still visible. `Element.checkVisibility()` is Baseline 2024
  ([MDN](https://developer.mozilla.org/docs/Web/API/Element/checkVisibility)); per-browser support of its
  `visibilityProperty` option is unverified.
- Do not rely on `document.activeElement` alone. The focus fixup rule moves focus to the viewport when the element
  stops being focusable ([WebKit bug quoting the spec](https://bugs.webkit.org/show_bug.cgi?id=237273)), but its
  timing against ResizeObserver and whether `blur` fires are unverified.

**§4.6 history.** Replace-on-sibling is right and follows from U3 plus U5. Three holes:

- **Deep link.** Entering at depth 2 leaves no entry below. The browser's Back leaves the app; `ViewBack` must not. So
  `ViewBack` is "up" (go to the parent path): `history.back()` if the previous entry is the parent, otherwise
  replace. That needs a depth index in `history.state`.
- **Jumping shallower** (changing mailbox while a message is open) must pop to that depth and then replace, or
  forward entries point at stale paths.
- **Aux state** is not in history. Whether Back dismisses an overlay is a second policy to record.

**§6 locality.** Avoidable, as derived in §2. The real limit is elsewhere: views with an alternative placement
(`Under`). Defining fit as "some placement assignment fits" keeps nestedness, but costs n × 2^u rules for u such
views. Cap u at 2 with a loud failure.

**§7 names.**

- `View` is fine and carries `view_key` well.
- `Layout` for the nested node is untrue once the decision is global: a nested node decides nothing. Keep `Layout`
  for the root, which decides, and call the nested nodes `Row` and `Column`.
- Risk to state in the doc: apps commonly name the component they pass to the router's `#[layout(..)]` attribute
  `Layout`; a glob import will collide. This is from experience, not a cited source.

## 4. The peak

```rust
Layout { axis: Row,                                   // the only decider, the only container
    View { level: 0, min: 14.rem() }
    View { level: 1, min: 20.rem(), view_key: folder }
    Column {                                          // geometry only
        View { level: 2, min: 28.rem(), min_block: 16.rem(), view_key: message, placeholder: .. }
        View { aux: tools_open, about: 2, min_block: 10.rem(), fallback: Overlay }
    }
    View { aux: inspector_open, about: 2, min: 18.rem(), fallback: Under }
}
ViewBack {}   // inside a View only; goes up one level
```

**Decision function.** `arrange(tree, state, (W, H)) -> Arrangement`:

1. Order = address recency over level views on the path and open aux views; ties by nearness to the focus, then
   declaration order; then the next level's placeholder.
2. k = the longest prefix for which some placement assignment has requirement <= (W, H). Among the fitting
   assignments take the preferred one (beside before under).
3. The head level view is always `Shown`.
4. Outside the prefix: a level view is `Behind`; an aux is `Overlay` over its anchor if it is the head and declares
   it, otherwise `Hidden` (still open).

**Evaluators.**

- Web: one per-state `<style>` per tree, n (× 2^u) rules against the root container. `inline-size` if no block
  minimum is declared, otherwise `size`.
- Blitz: the same function with the root's resolved size.
- Focus: `checkVisibility` on the last-focused view, in the ResizeObserver callback and after a state change.

**Geometry.** As in §4.4: grid tracks `minmax(requirement, share)`; `Behind` views stacked in their anchor's cell at
full size with `visibility: hidden`; overlays in the top layer.

**Residue.**

- Everything in the document's §5 except the locality item.
- CSP nonce for the style.
- Hydration-stable minted name and same-flush style update.
- Recency lost on reload (the order falls back to the route default).
- The cap on `Under` views.
- Focus-fixup timing.
- The history depth index, and the overlay-back policy.
- An open-but-Hidden aux needs a visible toggle; that is the app's job, so lint for it.
- A tree with `size` containment needs a definite block size.

**Strongest argument against.** One root container means the whole tree is decided from one rectangle. A subtree can
no longer adapt to its own box independently of the root: if a host resizes one group by a rule outside the tree's own
tracks, the thresholds are wrong. The construction answers this by owning every track (`minmax` from the
requirements), so the root's size determines every inner size. The price is that a `Layout` cannot be composed from
independently authored sub-layouts that each keep their own order: nesting a second `Layout` inside a `View` is
allowed, but it is a separate decision with a separate order, and the locality limit reappears exactly at that seam. I
judge that the right place for it: a seam the author chose, not one the primitive imposes.

A secondary argument: recency-based order is state the server cannot know. It is acceptable only because the
route-derived default is itself a valid order and the two agree at hydration.
