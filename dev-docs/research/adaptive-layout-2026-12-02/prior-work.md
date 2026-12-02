# Prior work on adaptive multi-pane layout

Report of the research lane (Sonnet), 2026-12-02, as delivered. The brief: find the best academic and industrial prior
work for one correct-by-construction solution to adaptive multi-pane layout. Every claim is checked against a source
with a URL; "unverified" marks anything not read in a primary source.

Method: web search plus fetches of primary pages. "Unverified" means I did not find or read a primary source. Several
of the original paper PDFs were not read in full; where a claim comes from a search summary or abstract, it is marked.

## 1. Academic

**Cassowary** (Badros, Borning, Stuckey, ACM TOCHI 8(4), 2001) is an incremental constraint solver based on the dual
simplex method. It handles linear equalities and inequalities.
[UW Cassowary page](https://constraints.cs.washington.edu/cassowary/index.html),
[UIST97 lineage](https://constraints.cs.washington.edu/solvers/uist97-tr.html). The page also says it became the
layout engine of macOS Lion (2011).

- Decides: continuous positions and sizes, with required and weighted constraints.
- Cost: cheap and incremental; I found no figures.
- Fit for a row of panes: it can do it, but it has no notion of "show or hide a pane". There are no alternatives, only
  numbers. Verdict: overkill, and it does not model visibility.

**Auckland Layout Model** (Lutteroth, Strandh, Weber, *Constraints* 2008). It specifies 2D layout with higher-level
constructs: areas with min, max and preferred sizes. These compile to linear constraints and are solved by linear
programming (lp_solve).
[Auckland PDF](https://cs.auckland.ac.nz/compsci705s1c/archive/2008/lectures/geraldpapers/aucklandlayout.pdf),
[HAL](https://hal.archives-ouvertes.fr/hal-00345425). I read the abstract only.

- Decides: sizes of a fixed set of areas.
- Fit: same as Cassowary. It resizes panes; it does not choose which panes exist.

**ORC layout** (Jiang, Lutteroth, Stuerzlinger, Du, CHI 2019). It adds OR-constraints to linear soft and hard
constraints. Each OR-clause is a hard constraint, and each alternative inside it is soft (for example "to the right of
X" or "start next row"). Designers set weights to prefer one alternative. Solved with Z3 (WMax).
[ar5iv](https://ar5iv.labs.arxiv.org/html/1912.07827)

- Decides: widget geometry and which alternative is active, so it is the closest academic model to "choose among
  arrangements".
- Cost: exponential in the worst case. Under 1 s for fewer than 175 constraints on a laptop, and "not yet fast enough
  for real-time interaction" per the authors, so layouts can be precomputed. Evaluated with 9 professionals
  (informal).
- Fit: choosing between "side by side" and "next row" is what ORC does. It does not model navigation or back
  behaviour, and it is a runtime solver, which is the wrong cost for a server-rendered Rust page.

**ORCSolver** (Jiang, Stuerzlinger, Zwicker, Lutteroth, CHI 2020) uses branch-and-bound with heuristic preprocessing
and runtime simplification of ORC specs. Abstract: near-interactive rates.
[arXiv 2002.09925](https://arxiv.org/abs/2002.09925). A search summary says "about two orders of magnitude faster"
([search result](https://www.cs.umd.edu/~zwicker/publications/ORCSolver-CHI2020.pdf)); I did not verify that number in
the paper.

**ReverseORC** (CHI 2021). It samples an existing UI at several sizes and infers an OR-constraint spec. It was tested
on the Word Ribbon and web pages. The authors say you cannot in general reverse engineer an arbitrary layout algorithm
from sample outputs. [arXiv 2202.11523](https://arxiv.org/abs/2202.11523),
[SFU](https://vvise.iat.sfu.ca/pubs/jiang2021reverseorc). Relevant only as a testing idea: sample the layout at many
widths.

**GRIDS** (Dayama, Todi, Saarelainen, Oulasvirta, CHI 2020). A mixed-integer linear programming model for grid
layouts. It enforces packing, alignment, grouping and preferred positions, and is used as a design-time wireframing
suggester (Python and Gurobi). [arXiv 2001.02921](https://arxiv.org/abs/2001.02921),
[project](https://userinterfaces.aalto.fi/grids)

- Decides: placement of elements on a grid, offline, for designers.
- Fit: not a runtime tool. It is irrelevant for a 1-D pane row.

**Master-detail adaptation in the literature:** I found no peer-reviewed paper that treats it specifically (one
search only; not exhaustive). The nearest sources are platform guidance, for example
[Android: adaptive](https://developer.android.com/develop/ui/compose/layouts/adaptive).

Academic takeaway: all of these solve continuous geometry. The pane problem is a discrete choice (a small set of
arrangements) plus navigation state, and no academic system covers navigation state.

## 2 and 3. Industrial systems

For each system the order is (a) deciding input, (b) nav and visibility relation, (c) expand/collapse, (d) hidden
state, (e) focus and accessibility, (f) SSR. Anything not stated is unverified.

### Android / Material 3 adaptive

Sources: [window size classes](https://developer.android.com/develop/ui/compose/layouts/adaptive/use-window-size-classes),
[list-detail](https://developer.android.com/develop/ui/compose/layouts/adaptive/list-detail),
[canonical layouts](https://developer.android.com/develop/ui/compose/layouts/adaptive/canonical-layouts),
[ThreePaneScaffoldNavigator](https://developer.android.com/reference/kotlin/androidx/compose/material3/adaptive/navigation/ThreePaneScaffoldNavigator),
[PaneAdaptedValue](https://developer.android.com/reference/kotlin/androidx/compose/material3/adaptive/layout/PaneAdaptedValue),
[layout package](https://developer.android.com/reference/kotlin/androidx/compose/material3/adaptive/layout/package-summary).

- Breakpoints on window width: compact below 600dp; medium 600 to below 840; expanded 840 to below 1200; large 1200 to
  below 1600 (optional); extra-large 1600 and up (optional). Height: compact below 480, medium 480 to below 900,
  expanded 900 and up. Sizes are of the app window, "explicitly not determined by the size of the device screen".
- Canonical layouts: list-detail, supporting pane (about 2/3 and 1/3; the page says 70/30 at expanded, equal at
  medium), feed.
- (a) The input is a `PaneScaffoldDirective`, computed from window info by `calculatePaneScaffoldDirective`. Its
  `maxHorizontalPartitions` is how many partitions the layout can be split into. Default instance is 1. A variant
  `...WithTwoPanesOnMediumWidth` exists. The directive is the only width-derived input.
- (b) Visible set = f(directive, destination history). `calculateThreePaneScaffoldValue` treats the current
  destination as highest priority, then fills remaining partitions in the order Primary, Secondary, Tertiary. A pane
  that does not fit gets its `AdaptStrategy` (Hide, Levitate, Reflow). `PaneAdaptedValue` is Expanded, Hidden,
  `Levitated(alignment)` (a floating pane, with a scrim) or `Reflowed(reflowUnder)`. `isDestinationHistoryAware`
  controls whether history is considered. So Android derives visibility from nav history plus a width-derived number.
- Back: `BackNavigationBehavior` values are `PopUntilScaffoldValueChange` (the default), `PopUntilContentChange`,
  `PopUntilCurrentDestinationChange` and `PopLatest`. In a multi-pane layout the default back may exit the screen,
  because changing the detail item does not change the layout. In single pane it skips to the list. The docs warn that
  `PopLatest` may "produce unintuitive results" if the device size changes mid-navigation, since multi-pane stacks can
  contain detail-to-detail hops that single-pane cannot.
- (c) The canonical-layouts page states that state is preserved:
  - Expanded to narrower: the detail stays and the list hides.
  - Narrow with detail only, then widened: list plus detail, with the item shown as selected.
  - Narrow with list only, then widened: list plus a placeholder detail.

  The navigator's content key must be Parcelable so it survives configuration changes.
- (d) Hidden panes: unverified. (e) Focus and accessibility: unverified; the docs only describe predictive-back
  animations. (f) SSR: not applicable.

### Apple SwiftUI NavigationSplitView and UISplitViewController

Sources: [NavigationSplitView doc (.md)](https://developer.apple.com/documentation/swiftui/navigationsplitview.md),
[UIKit delegate](https://developer.apple.com/documentation/uikit/uisplitviewcontrollerdelegate/splitviewcontroller(_:collapsesecondary:onto:).md).

- (a) The input is the horizontal size class. Apple's text: on watchOS and tvOS, and at "narrow sizes like on iPhone
  or on iPad in Slide Over", the view collapses all columns into a stack and shows the last column that displays
  useful information. The "narrow" criterion is not given numerically.
- (b) Selection bindings drive the detail; the visible set is derived from the selection. When collapsed, the stack is
  derived from the same selection. `columnVisibility` (automatic, all, doubleColumn, detailOnly) only applies in
  regular sizes: "The split view ignores the visibility control when it collapses". `preferredCompactColumn` (sidebar,
  content, detail) is a binding, and tapping Back changes it from detail to sidebar. A `NavigationStack` can be
  embedded in a column.
- (c) The binding for selection survives the transition by design. Community reports of reset on background or resize
  are real but are forum posts, not Apple statements:
  [selection nil on background](https://developer.apple.com/forums/thread/733472),
  [2-column loses state when minimized](https://developer.apple.com/forums/thread/724258),
  [preferred-compact-column reset on path change](https://developer.apple.com/forums/thread/854395).
- Classic UIKit: on collapse the delegate may fold the secondary into the primary. By default the primary's
  `collapseSecondaryViewController` runs, and a `UINavigationController` pushes the secondary onto its stack. On expand
  the separate method is called. A delegate returning true means "do nothing".
- (d), (e), (f): unverified.
- `.inspector` and `preferredCompactColumn` size-class details beyond the above: not read.

### Flutter AdaptiveScaffold

[pub.dev](https://pub.dev/documentation/flutter_adaptive_scaffold/latest/flutter_adaptive_scaffold/AdaptiveScaffold-class.html)

- (a) Width breakpoints (small, medium, mediumLarge, large, extraLarge, with a separate drawerBreakpoint). Each
  breakpoint gets its own body and secondaryBody slot, with `bodyRatio`.
- (b) No nav history; there is no stack. You supply the slots.
- (c), (d), (e), (f): the page says nothing about state preservation or accessibility.
- The page says the package "has been discontinued". It is therefore a negative lesson: slot-per-breakpoint was not
  sustainable.

### WinUI

[NavigationView](https://learn.microsoft.com/en-us/windows/apps/design/controls/navigationview),
[TwoPaneView](https://learn.microsoft.com/en-us/windows/apps/design/controls/two-pane-view)

- NavigationView display modes depend on its own width. `Auto` goes from `LeftMinimal` at 640px or less, through
  `LeftCompact` (641 to 1007), to `Left` at 1008 and up. The thresholds are `CompactModeThresholdWidth` and
  `ExpandedModeThresholdWidth`.
- TwoPaneView modes are `Wide`, `Tall` and `SinglePane`. Wide when width is above `MinWideModeWidth` (default 641).
  Otherwise Tall if height is above `MinTallModeHeight` (default 641). Otherwise `SinglePane`. `PanePriority` (Pane1
  by default) picks the survivor in single-pane mode. The input is the control's own size, not the window.
- TwoPaneView has no navigation state at all. In the single-pane case, the sample moves the Pane2 content into Pane1
  in the `ModeChanged` handler. `ModeChanged` does not fire on first load, so the default XAML must already be
  correct. This is a documented first-paint rule.

### Ionic split-pane

[docs](https://ionicframework.com/docs/api/split-pane)

- (a) The `when` prop takes a boolean, a media query or a size name. Default is `(min-width: 992px)`; xs 0, sm 576,
  md 768, lg 992, xl 1200. This is viewport based.
- (b) Below the breakpoint the pane collapses and the menu is hidden. It is not a stack; the app's router handles
  navigation separately.
- `ionSplitPaneVisible` fires when visibility changes. Hidden state, focus and SSR: unverified.

### Web: container queries, Every Layout, react-resizable-panels

- [MDN container queries](https://developer.mozilla.org/en-US/docs/Web/CSS/CSS_containment/Container_queries):
  `container-type: inline-size` makes the container's inline size the input, and applies layout, style and
  inline-size containment. Without an eligible container, container query units default to small-viewport units.
  Style queries and Baseline status: not read, unverified.
  - (a) The input is the container's width. (b) There is no nav state; CSS can only hide or show. (c) Hiding with CSS
    keeps the DOM, so scroll and state are kept; this is my inference and I did not verify it. (e) Hidden elements
    need `display:none` or `inert` to leave the tab order: unverified here. (f) CSS is the only listed system that
    renders correctly before any measurement, if the query is the same on the server and in the browser.
- [Every Layout Switcher](https://every-layout.dev/layouts/switcher/): `flex-basis: calc((threshold - 100%) * 999)`
  flips between a row and a stack by container width, without media queries. Limitations: only one column or
  equal-width columns, a fragile mechanism, and a `limit` quantity query for crowding.
  [Sidebar](https://every-layout.dev/layouts/sidebar/): a fixed-basis sidebar, a flex-grow 999 main area, and
  `min-inline-size: 50%` so that they stack when the main area would drop to 50% or less. It is a two-element pattern
  only. Neither knows about navigation or back.
- [react-resizable-panels](https://github.com/bvaughn/react-resizable-panels): the Group docs warn that "Slight layout
  shift may occur when server-rendering panels with percentage-based default sizes". `defaultLayout` plus
  `onLayoutChanged` persist layout. Collapsible panels are supported, and separators improve keyboard accessibility.
  It is about user-resizable sizes, not about adaptive pane choice.

## 4. Synthesis

**Common model.** Every serious system reduces to a pure function from (available size, nav state) to a set of
visible panes:

1. A size input is quantised into a small number of "how many panes fit" values: Android `maxHorizontalPartitions`,
   Apple compact vs regular, WinUI Wide, Tall or SinglePane.
2. A priority order over panes decides which ones win when not all fit. Android uses Primary, Secondary, Tertiary with
   the current destination first. WinUI uses `PanePriority`. Apple uses "last column showing useful information".
3. Navigation state is selection and history, kept outside the layout. Collapse reinterprets it as a stack (Apple,
   Android) rather than deleting it.
4. Android and Apple are the only two that tie size and navigation together and document state-preserving expand and
   collapse.

**Disagreements.**

- Size source: window (Android, Ionic) versus own container (WinUI, CSS container queries).
- Back stack under multi-pane: Android exposes four `BackNavigationBehavior` options precisely because the answer is
  not obvious. Apple's model (selection drives the stack) has no separate history.
- Whether hidden panes are removed (Android `Hidden`, Apple collapse) or reflowed, levitated or moved (Android
  `Reflowed` and `Levitated`, WinUI moving content between panes).
- Numbers: Android 600 and 840dp; WinUI 641 and 1008px; Ionic 576 to 1200px; none agree.

**Reported pitfalls** (source-labelled):

- Selection lost on collapse or background in SwiftUI: community forum reports (links above), not Apple statements.
- Android: back in multi-pane can exit the screen, and `PopLatest` can produce unintuitive results after a resize
  (official docs).
- WinUI: `ModeChanged` does not fire at load, so the markup must already be a valid default (official docs).
- react-resizable-panels: layout shift in SSR with percentage defaults (official docs).
- Flutter AdaptiveScaffold: the package is discontinued; I did not find why.
- "Double back buttons" and "flash on first render" for NavigationSplitView or the Material scaffolds: no primary
  source found; unverified.

**Implications for the design under review** (my inferences, not verified claims):

- Model the visible set as a pure function of (pane-count-that-fits, priority order, nav selection). Derive the stack
  from selection, as Apple and Android do.
- Keep selection in one place, outside layout state. That is the one thing every platform does to survive resize.
- For SSR, container queries or CSS with no measurement are the only listed mechanism that is correct at first paint.
  Platform scaffolds rely on measuring.
- Check hidden panes for focus order. I found no source on it in any system, so treat it as an open gap.
