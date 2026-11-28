#!/usr/bin/env bash
#
# check-output-budgets.sh   (backlog row 532)
#
# Budgets of the BUILT output that no other gate holds: the CSS bytes each prerendered page loads, and the hydration time of
# six pages. (The wasm size is row 371's.) Both budgets are shrink-only ratchets in the existing budget-file idiom
# (scripts/lib/ratchet.py): a raise passes only against a `js-grant: <column>=<n>` row open at the merge base, so a budget
# is raised by the owner and never by the diff that needs the room.
#
#   scripts/check-output-budgets.css.budgets.tsv         column `bytes`  one row per page: the bytes of every stylesheet its
#                                                        <head> links plus its inline <style> blocks, as built (release). The
#                                                        number is deterministic, so the budget is the measured value: a
#                                                        page one byte over is red, one that shrank must write the drop back.
#   scripts/check-output-budgets.hydration.budgets.tsv   column `value`  one row per page of the fixed set, in ms: the CEILING
#                                                        the median hydration time may not pass (a ceiling with headroom, not
#                                                        a target). The grant column is `value`.
#
# WHERE EACH BUDGET RUNS, AND WHY. Both need a RELEASE site (CSS is minified by the release asset pipeline and a debug build's
# bytes differ; hydration of a debug wasm says nothing), and a release SSG build is about 9 to 50 minutes and 6 GB, plus a
# browser for the hydration. A gate that builds per commit is not an option, so this is how the repository already treats
# a check of that cost (the release suite, scripts/deploy-preview.sh: one release build of the exact tree, kept under
# `$LANE_TGT/release-suite/site/<site key>/public`, row 513): the check runs on THAT build.
#   - In scripts/run-gates.sh (every commit, no build, ~1 s) the gate runs its STATIC half: both budget files parse, name the
#     fixed page set, and their raises against the merge base are granted (the ratchet's steps 2 to 4). A budget cannot be
#     raised or deleted without the grant.
#   - With a built release site the MEASURING half runs: `--site <public dir>` compares every page's CSS bytes with the
#     table, `--hydration` also serves the site, loads the six pages in Chromium and compares each page's median with its
#     ceiling. This is the form the deploy runs on its kept release build (one line in scripts/deploy-preview.sh, after the
#     suite verdict; the lane that built this gate had no right to edit that file, so the line is the main loop's).
#   The hydration half says so: it runs on a release build only, with a browser, on a machine that is doing little else.
#
# THE CSS BUDGET. Per page: the sum of the sizes of the files its stylesheet <link>s name (resolved inside the site dir)
# and of its inline <style> blocks. Pages are the `index.html` files of the site (not 404.html). A per-page row means a raise of
# the shared bundle is charged to every page: the red text says which `bytes=<n>` grant covers it (n = the summed raise).
#
# THE HYDRATION BUDGET. Hydration time is navigation start to `html[data-hydrated="true"]` (playwright/tools/measure-hydration.mjs,
# fresh browser context per load, one uncounted warm-up round, rounds interleaved across the pages). Measured on a release build of ec49661 on this 4-core machine at load average 7 to 8 (other lanes
# building: the worst case), three independent runs of 9 counted loads per page (27 samples; min / median / max ms): / 1144 / 1298 / 1589,
# button 430 / 552 / 765, dialog 432 / 571 / 668, combobox 591 / 703 / 973, sidebar 641 / 975 / 1258, data_table 635 / 774 / 938. The
# median of one 9-load run moved at most 32 % between runs (sidebar 816 to 1077) and single loads reach 1.6 x the median, so the budget
# gates the MEDIAN of a run, never a load, and the ceiling is the slowest sample seen x 1.25 rounded up to 50 ms: / 2000, button 1000,
# dialog 850, combobox 1250, sidebar 1600, data_table 1200, which is 1.4 to 1.7 x the median of medians. A run is red when a page's
# median passes its ceiling: a slowdown of more than about 40 to 70 % of a page, or the +1500 ms of the delay fixture, is caught; run-to-run
# noise is not. Recalibrate with `--update-hydration run1.json run2.json run3.json` (shrink-only: a higher ceiling needs the grant).
#
# Usage: scripts/check-output-budgets.sh [--site DIR] [--hydration [--runs N] [--hydration-delay-ms N]] [--self-test]
#        scripts/check-output-budgets.sh --site DIR --update-baseline [--allow-raise "row N why"]
#        scripts/check-output-budgets.sh --update-hydration measurement.json [more.json ...] [--allow-raise "row N why"]
#        scripts/check-output-budgets.sh --site DIR --measure           print the CSS bytes per page, check nothing
# Exit status: 0 clean; 1 over a budget, unwritten drop, or a raise without a grant; 2 bad usage.
set -uo pipefail
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo"
exec python3 -I scripts/lib/output_budgets.py "$@"
