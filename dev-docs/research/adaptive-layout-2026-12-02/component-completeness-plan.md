# Component completeness: the first plan (2026-12-02)

Status: **first plan, shown to the owner on 2026-12-02**. The owner set the layout part aside for its own design
(`design.md`, which replaces the "no layout components" stance below) and asked for the whole plan to be revised
after that. The revision adds the text compositor (read as two gaps: a rich-text composer, and text-layout primitives
such as wrapping, clamping, measuring and a typography scale), which this plan does not mention.

## Inventory (from the repository on 2026-12-02)

- **86 components:**
  - overlays: dialog, sheet, drawer, popover, hover card, tooltip
  - menus: dropdown, context, menubar, navigation
  - forms: field, form, input group, OTP, combobox, select, the date pickers with time, color picker
  - data: data table, virtual list and grid, the justified photo wall
  - charts: 7 types
  - chat: message, message scroller, attachment, markdown, code block
  - media: carousel, lightbox, avatar
- **No component yet for:**
  - an image with a loading state
  - a tree view
  - a number field (only the date-picker segments use a spinbutton)
  - a file drop zone
  - a rating
  - a wizard stepper
  - a guided tour
  - swipe actions on list rows
  - pull-to-refresh
- **Apple-class qualities mostly absent:** no `backdrop-filter` materials, no support for the user's system text size,
  and safe-area insets appear only once.
- **Building blocks the Image primitive can reuse:**
  - `primitives/src/avatar.rs` already tracks an image's loading, loaded and failed states.
  - `primitives/src/activity.rs` already shares one viewport observer across the page.

## Step 1: the evaluation (one research note)

Two lanes in one batch:

- **Sonnet:** a capability table of the reference systems from their current docs: SwiftUI and the Human Interface
  Guidelines, React Aria and Spectrum 2, Base UI and Radix, upstream shadcn, MUI, Mantine, Fluent 2, Material 3 and
  Ark UI.
- **Haiku:** our own components and variants mapped into the same rows.

The main loop writes the note:

1. **A coverage table** by category: actions, inputs, selection, collections, navigation, overlays, feedback, media,
   layout, data display, charts, chat. Each cell says full, partial or missing, with evidence.
2. **Range of use:** for each category, whether our parts can be combined to cover typical apps (dashboard, settings,
   store, chat, media gallery, form-heavy admin).
3. **Apple-class qualities** that are not components:
   - material tokens
   - the user's text size
   - safe areas
   - spring motion
   - reduced transparency and contrast
   - sheet stop heights (row 544)
   - gestures (row 548)
4. **A verdict, then ranked gaps** in three tiers: needed for general use, expected at a polished level, niche or out
   of scope.

## Step 2: backlog rows for the gaps

The expected ranking, which the evaluation confirms or changes:

- **Must have:** an Image primitive, NumberField, TreeView, a file drop zone.
- **Expected at a polished level:**
  - material tokens and support for the user's text size
  - swipe actions on list rows (on row 548)
  - Stepper, Rating, Tour
- **Layout:** set aside by the owner on 2026-12-02 for its own design; see [`design.md`](./design.md).
- **Placement:** after the current "Next" list (547, 553, 552, 542), with the Image primitive first among them.

## The Image primitive, in detail

| Part | Design |
|---|---|
| Props | `src`, `alt`, and required `width`/`height` (the aspect ratio is reserved, so there is no layout shift). Plus `srcset`/`sizes`, `fit`, `placeholder: Blur(data_uri) \| Color(token) \| None` and `priority`. |
| States | One load state machine, taken out of `avatar.rs`. Avatar then uses it too, so there is only one copy. The page reads `data-state="loading\|loaded\|error"`. |
| Prerendered HTML | The placeholder (a tiny image of about 300 bytes, blurred with CSS) sits under an `<img loading="lazy" decoding="async">`. A `priority` image loads eagerly with `fetchpriority="high"`. The blurred preview needs no script. |
| Viewport only | The browser's own lazy loading fetches images only near the viewport. The fade is a CSS opacity change that starts on load, so it only ever plays on screen. No new observer. |
| Already cached | At hydration, an image that is already `complete` (read through the bridge) shows at once, with no fade. |
| Reduced motion | The image replaces the preview instantly, with no fade. |
| Load failure | A fallback slot, defaulting to the alt text on the placeholder colour. |
| Making previews | Owners pass a data URI; the docs show how to make one. No new dependency. |
| Who uses it | Avatar, Lightbox, the photo wall, Attachment and Carousel, each as a follow-up. This removes their separate loading code. It may bear on row 547's photo-wall placeholder bug; that is not assumed. |
| Tests | Playwright with held-back image responses: the preview shows, then fades; no fade under reduced motion; a cached image shows with no fade; the error state shows the fallback; no layout shift; an off-screen image is not requested until it is scrolled to; the install smoke passes. |

**The strongest argument against it:** upstream shadcn ships no Image, because frameworks like `next/image` already do
this, and it widens the scope before the ports. **The answer:** the library already keeps image loading in at least
two places (Avatar and the photo wall's placeholder); one primitive removes that duplication, and Dioxus has no
`next/image`.
