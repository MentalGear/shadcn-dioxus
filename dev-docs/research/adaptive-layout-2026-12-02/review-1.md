# Independent review 1: the window-over-a-path proposal

Report of an independent Fable reviewer, 2026-12-02, as delivered. The reviewer saw only the round-1 proposal (a
`PaneLayout` that shows the last *k* levels of the navigation path, decided by generated container queries with a
`--dx-pane` verdict read back by Rust) and the web, not the repository. The owner's question to it: were horizontal
(vertical stacking) and mixed (2D) layouts considered, and is this truly the most elegant solution by construction?
The main loop accepted every point; see `design.md`.

## Verdict

No. The proposal is 1-D and width-only: vertical stacking, 2-D layouts and height appear only as cited prior work
(Android Reflow, WinUI Tall), not in the construction. "Window over a path" is a special case of a deeper root, and
three mechanism details break as written.

## 1. Defects (concrete scenarios)

- **"Last k levels" cannot keep an early pane.** Tablet, k=2, a chat app that should keep the sidebar and the thread
  while the list falls behind: a suffix window cannot say that. A pinned pane is the same case.
- **Auxiliary panes have no order.** Inspector open inline at 1400px; the user narrows the window. Under
  `collapse: Overlay` it either becomes a sheet covering the content unasked, or vanishes. Android levitates a pane
  only "when it's the current destination"
  ([AdaptStrategy](https://developer.android.com/reference/kotlin/androidx/compose/material3/adaptive/layout/AdaptStrategy)).
  The model lacks the fact "which pane was addressed last".
- **`PaneBack {}` is drawn as a sibling of `PaneLayout`.** Container queries only condition "a query container's flat
  tree descendants" ([css-conditional-5](https://www.w3.org/TR/css-conditional-5/)). A sibling, or the layout root
  itself, cannot see the verdict.
- **A behind pane that is "out of flow" has no stated size.** If its box collapses or changes width, the content
  reflows and the scroll offset is clamped; the scroll memory is lost while the pane is still mounted. (Inference from
  how scroll clamping works; not source-checked.)
- **First paint is only correct when depth is in a prerendered path.** On a static host, depth carried in a query,
  fragment or client-only route renders as depth 0 and hydrates to depth 2: the phone flashes the list before the
  message.
- **Focus on resize.** Reading `--dx-pane` on resize "for focus moves" moves focus when the user only rotated the
  device. Focus should move on resize only when the focused element's pane stopped being visible.
- **`--dx-pane` is a second owner.** It is a token that runs parallel to what the browser actually painted, and the
  two can disagree (a cascade override, an unsupported query).
- **History policy conflicts with layout independence.** With three panes visible, Back after A then B deselects the
  message. That is right on a phone and surprising on desktop. It is a policy that must be chosen once, not a
  derivation.

## 2. Does the model generalise?

Not as stated. The deeper root:

> **A layout is a tree of splits. Each split has an axis and a priority order over its children, derived from app
> state. It shows the longest priority-prefix whose minimum sizes fit along its axis in its own container. Each child
> that does not fit takes its declared fallback.**

- **Path**: one split whose order is "deepest first". The proposal is exactly this case.
- **Auxiliary, closed, pinned**: open/closed is app state, and a closed pane is not in the order. Pinned means always
  in the prefix, so its min is part of the split's base min. An aux pane's rank is its activation recency.
- **Vertical stacking**: this is a fallback, not a new layout. "Under(pane)" applies when the inline axis fails and
  the block axis fits. WinUI does this: width <= MinWideModeWidth and height > MinTallModeHeight gives Tall, else
  SinglePane ([TwoPaneView](https://learn.microsoft.com/en-us/windows/apps/design/controls/two-pane-view)). Android's
  `Reflow(reflowUnder)` applies only in a single-partition layout: "if the current layout can have more than one
  horizontal partition, the pane will never be reflowed"
  ([Reflow](https://developer.android.com/reference/kotlin/androidx/compose/material3/adaptive/layout/AdaptStrategy.Reflow)).
- **2-D (IDE, dashboard)**: nested splits with alternating axes. A subtree's min is the min of its top-priority child
  alone, so each decision stays monotone, greedy and precomputable. The browser composes nested containers, so there
  is no cross-product of rules.
- **Height as input**: needed for Under and for column splits. It costs `container-type: size`, which applies size
  containment ([css-conditional-5](https://www.w3.org/TR/css-conditional-5/)), so the split needs a definite block
  size from outside or it collapses.
- **Multiple paths**: each split owns its path. When an outer split collapses to one child, it shows the subtree
  holding the most recently activated pane. That is the same order, one level up.

## 3. Mechanism claims against platform facts

- **Containment**: `inline-size` applies style plus inline-size containment; `size` applies style plus size
  containment (same spec). Pane tracks must therefore be explicit; a content-sized (`auto`) pane does not work.
- **Layout containment**: the CSSWG resolved in 2024 that container-type does not force layout containment but does
  force an independent formatting context
  ([minutes](https://lists.w3.org/Archives/Public/public-css-archive/2024Jul/0630.html)); WebKit fixed it
  ([bug 277122](https://bugs.webkit.org/show_bug.cgi?id=277122)). Chrome and Firefox shipping status is unverified.
  Where layout containment still applies, a `position: fixed` sheet inside the container is trapped in it
  ([MDN contain](https://developer.mozilla.org/docs/Web/CSS/contain)), so the overlay must go to the top layer.
- **Nested containers**: unnamed queries hit the nearest container. A pane that is itself a container intercepts them,
  so every split needs a generated `container-name` (the spec allows targeting "even if it's not the nearest ancestor
  container").
- **Style queries**: custom-property style queries are newly Baseline (Chrome 111, Safari 18, Firefox 151, per
  [web.dev May 2026](https://web.dev/blog/web-platform-05-2026)); Firefox stable shipping is not independently
  confirmed. They are not needed: attribute selectors times size queries suffice, and that is one less feature for
  Blitz.
- **`display: none`**: "destroys its rendering state" ([web.dev](https://web.dev/articles/content-visibility)); wrong
  for root 5.
- **`content-visibility: hidden`**: preserves rendering state and removes the content from the a11y tree and
  find-in-page
  ([Chrome](https://developer.chrome.com/docs/modern-web-guidance/guides/performance/defer-rendering-heavy-content)).
  Whether an inner scroller's offset survives is unverified.
- **`visibility: hidden`**: unfocusable, out of the a11y tree, box and scroll kept. This is the right default but I
  found no source confirming it; it stays a spike.
- **`inert`**: right for panes under a scrim (still painted), not for behind panes. Not source-checked.
- **`hidden=until-found`**: Safari support is disputed between sources
  ([caniuse](https://caniuse.com/mdn-html%5Fglobal%5Fattributes%5Fhidden%5Funtil-found)); do not depend on it.
- **ResizeObserver**: runs inside "update the rendering" ([spec](https://drafts.csswg.org/resize-observer/)). After
  layout and before paint is my recollection of the HTML spec, not verified.
- **Reading a computed custom property**: `getComputedStyle().getPropertyValue('--x')` works but forces style and
  layout. From memory, not source-checked.
- **Blitz**: Stylo has `@container` rule code
  ([docs.rs](https://docs.rs/stylo/0.17.0/src/style/stylesheets/container_rule.rs.html)); Blitz wiring is unverified.
  Blitz has no JS, so the read-back cannot exist there.

## 4. The one construction: `Split`, a tree of prefix-fit decisions

```rust
Split { axis: Row, order: route.depth(),           // levels: deepest first
    Pane { level: 0, min: 14.rem(), keep: false }  // level => fallback is Behind (by type)
    Pane { level: 1, min: 20.rem(), view_key: folder }
    Split { axis: Column, level: 2,                 // nested: message above thread tools
        Pane { min_block: 16.rem(), view_key: message, placeholder: .. }
        Pane { aux: tools_open, min_block: 10.rem(), fallback: Overlay } }
    Pane { aux: inspector_open, min: 18.rem(), fallback: Under(level 2) }
}
```

- **Types carry the roles.** A `level` pane can only fall Behind (reachable by back). An `aux` pane must declare
  Overlay, Under or Hidden, and takes its `open` signal from the app model. Illegal combinations do not compile.
- **One pure `arrange(split, state, inline, block)`** is the only owner of the decision. It has two evaluators:
  - Web: CSS emitted at render time into the SSR output, per split, as named container queries times state
    attributes (`data-depth`, `data-open`, `data-active`). The linear, per-split rule count is what makes the 2-D
    case affordable.
  - Blitz: the same function called with the layout's own sizes.
- **Geometry.** Every split is a grid. In stack mode all children share one cell (`grid-area: 1/1`), and behind panes
  are `visibility: hidden` at full cell size, which fixes the size defect. Under moves a pane to a second row. Overlay
  uses the top layer.
- **No `--dx-pane`.** Rust reads the fact it needs from its owner: the pane's computed `visibility` and the open state
  of the overlay, in a ResizeObserver callback and after a state change. Focus moves on a path transition, or when the
  focused element's pane is no longer visible; never otherwise.
- **`PaneBack` is a descendant of a pane by construction**: it takes a pane context, so it cannot be placed outside.
- **Depth must derive from a prerenderable route**; a layout whose order reads client-only state fails loudly at
  build.

**Residue (test or loud failure only)**

- Per-engine behaviour of `visibility: hidden` for scroll, focus and the a11y tree.
- Chrome and Firefox status of the layout-containment change.
- Whether the same element can be inline in one mode and top-layer in another.
- Equivalence of the CSS and native evaluators, by sampling width times height times state (the ReverseORC method the
  proposal already names).
- A definite block size for `size` containers: assert it in dev.
- An on-screen keyboard changing block size mid-typing.
- The history policy for same-level replace.
- Blitz container queries.

**Strongest argument against**

Each split decides locally. In a narrow IDE the outer row drops the inspector before the inner column would drop the
terminal, even if the user values the inspector more. A cross-split trade-off needs a global order, which brings back
the cross-product of rules or an ORC-style solver. My answer: accept it. A global preference is expressed by
restructuring the tree, and the user-rearrangeable docking that would really need a solver is out of scope for an
adaptive primitive.

A secondary argument: the tree is more than the email case needs. But the email case is the one-split instance and
costs nothing extra, while the path-window model would have to be replaced, not extended, at the first dashboard.
