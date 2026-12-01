---
id: 550
title: "Every gate reuses its pass when the files it really read are unchanged, recorded by tracing the run, not declared"
status: "APPROVED 2026-12-01, measure first. Not started. Its neighbours are row 320 (the cargo gates'…"
size: "M (inferred)."
area: tooling
updated: 2026-12-01
---

# Row 550: Every gate reuses its pass when the files it read are unchanged

## Item

`scripts/run-gates.sh` reuses a stored pass only for the nine cargo gates (row
[320](./done/320-skip-the-cargo-gates-when-the-rust-tree.md)). The other 113 gates run on every call, so a
documentation-only commit still waits for all of them. The slowest are self-tests that do not depend on the change:
`check-suite-reuse` (about 140 s) and `check-select-css` (about 75 s). Extend the reuse to every gate: a gate whose
inputs are unchanged since its last pass on this machine is not run again.

The owner's words (2026-12-01), on whether the gates run only what a documentation change needs: "Ok, if done properly".

## Status / trigger

APPROVED 2026-12-01, measure first. Not started. Its neighbours are row 320 (the cargo gates' reuse) and row
[513](./done/513-release-suite-reuse-across-spec-only-changes.md) (release-suite reuse across spec-only changes).

## Size

M (inferred).

## Detail

- **"Properly" means the inputs are recorded, never declared.** A hand-written input list goes stale the first time a
  gate starts reading a new file, and a stale list is a false pass. So a gate's inputs are what it really read on the
  run that passed:
  - the run goes under `strace -f` (present in the container);
  - it records every file opened or checked, including the ones that do not exist, so creating one changes the key;
  - it records every directory listed, so a new file under a glob such as `dev-docs/backlog/*.md` changes the key;
  - it records every program executed, so `node`, `python3` and the tools' versions are inputs.

  The gate's key hashes:
  - each of those paths with its content, or its absence, or its listing;
  - the gate's command line;
  - the bytes of `run-gates.sh` and of the store's own script.
- **What tracing cannot see is excluded from reuse by construction.** A gate is never reused if its traced run:
  - opened a network connection;
  - read the environment beyond a fixed list that goes into the key;
  - or ran `git`. Git reads objects, not working files, so a ratchet comparing against the merge base would hash
    every pack. A git gate's key instead holds the SHAs of `HEAD^{tree}` and of the merge base it resolved.
- **The cargo gates keep row 320's key.** Tracing a compiler is heavy, and their input set is already exact.
- **Measure first.**
  - Trace one full gate run and report how many gates read only working-tree files and are reusable.
  - Report how many ran `git` and get the SHA key, and how many are excluded.
  - Report the cost of tracing on the run that records.
  - Replay this round's three documentation commits (`c13af77`, `64299dd`, `848a625`): the wall time with the reuse
    against today's (about 10 to 15 min each).
  - If tracing costs more than it saves, the row stops there with its numbers.
- **Proof.**
  - `check-gate-reuse` extends to every gate. Each of these must change the key:
    - changing a recorded input;
    - creating a file the gate probed for and did not find;
    - adding a file to a listed directory;
    - changing the gate's own script.
  - A negative control: a gate made to read an extra file without that file being traced (by stubbing the tracer) is
    caught by the audit sample below.
  - **The audit sample:** each run also really runs one reusable gate, chosen at random, and compares its verdict
    with the stored one; a disagreement deletes that gate's store and is reported red.
  - `deploy-preview.sh` runs every gate with `--no-reuse` before a deploy, so a deployed tree never rests on a reused
    pass.
- **Residue.**
  - A gate whose verdict depends on the time of day is outside the model; the audit sample is what would catch one.
  - The first run after any change to `run-gates.sh` reruns everything.
  - The store is per machine, as row 320's is.
