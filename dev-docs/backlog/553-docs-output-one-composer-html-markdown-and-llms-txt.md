---
id: 553
title: "Docs output: one component list renders the navigation and llms.txt; one composer renders each page as HTML and Markdown; no uncompiled example"
status: "APPROVED 2026-12-01. It comes before the ports, by the owner's rule of 2026-11-07, \"every row that…"
size: "S (inferred)."
area: docs
updated: 2026-12-01
---

# Row 553: Docs output

## Item

The whole design, its map and its sources:
[`drafting-ui-one-owner-per-fact-2026-12-01.md`](../research/drafting-ui-one-owner-per-fact-2026-12-01.md). The docs
are read by people and by LLMs. Every fact in them has one owner (the principle in
[`decisions.md`](../decisions.md)), and every output is rendered from those owners:

| Fact | Owner |
|---|---|
| Props | the `///` comments in the code; `preview/build.rs` already generates each page's props table, and `check-props-docs` keeps every prop documented |
| Prose | each component's `docs.md` |
| Examples | the compiled `variants/` |
| The list of components | row [542](./542-one-generated-item-table-read-by-the-gates.md)'s item table |

1. **One composer, two outputs.** The site build already merges the generated props table, the `docs.md` prose and
   the compiled variants into each page's HTML. It writes the same page as Markdown next to it. Nothing is converted
   or written by hand twice.
2. **One component list, two renderings.** The list that builds the site's navigation also renders `llms.txt`, the
   index convention for LLMs: one line and a link per page, at the site root.
   - `docs.md` and `llms.txt` are not redundant: `docs.md` is a page's content, and `llms.txt` is the index of pages.
   - Neither is written by hand twice.
3. **No uncompiled example.** A gate requires every Rust block in a `docs.md` to be a compiled variant included by
   name, so an example cannot drift from the API.

The owner's words (2026-12-01): "how would docs.md and llm.txt differ? or wouldn't they be mostly redundent? can we
possibly unify them?", then "very well, make sure all is documented properly."

## Status / trigger

APPROVED 2026-12-01. It comes before the ports, by the owner's rule of 2026-11-07, "every row that would be needed whether or not the port happens comes first",
and it helps every reader of the docs now. When the row opens, check the then-current Dioxus first (row
[551](./551-drafting-user-and-llm-generated-ui-compiled-in-the-browser.md)'s Dioxus check); Dioxus has no official
`llms.txt` on 2026-12-01. The component list comes from row 542's item table once that table carries it. Until then it comes from the list the site already
builds its navigation from, and the change of source is one line.

## Size

S (inferred).

## Detail

- **Proof.**
  - Every page exists as HTML and as Markdown with the same sections.
  - `llms.txt` names exactly the pages in the navigation (a gate compares the two).
  - A `docs.md` with an inline Rust block that is not a compiled variant makes the new gate red (negative control).
- **Residue.** The prose can still be wrong; it can no longer drift from the API or the examples.
- **Related.** Row [554](./554-the-prelude-one-model-changed-only-by-update-and-its-message-log.md)'s size budget
  measures the prelude's part of this output. Row [551](./551-drafting-user-and-llm-generated-ui-compiled-in-the-browser.md)
  uses it as the reference for users and LLMs.
