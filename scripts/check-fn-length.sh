#!/usr/bin/env bash
#
# check-fn-length.sh   (backlog row 542, first lane; the count of row 533)
#
# Functions outside components stay short: the NUMBER of non-component functions over 70 lines, per crate, can only
# shrink. A function is a component when it carries `#[component]` or returns `Element`; test code (`#[cfg(test)]`
# modules and files, `#[test]` functions, files under tests/) is out. Clippy's `too_many_lines` cannot skip components
# (87 of 364 in primitives exceed 70), hence this gate. It reads the generated item table of the workspace
# (scripts/attr-spread-collision-checker/src/bin/item-table.rs: a `syn` walk over every `.rs` file of every workspace
# member, any `cfg`, written fresh on every run and never committed) and counts the rows of kind pure, effectful, hook
# and unknown whose length, `fn` keyword to closing brace, is above 70, in the crates `primitives`, `cli` and
# `decision-kernel` (row 533's scope; the table covers every workspace member, so another crate joins by one name in the
# gate's CRATES).
#
# A count, not function names: the JavaScript-to-Rust port (row 434) rewrites, moves and deletes long hooks, so a named
# baseline would need a grant at every move; a count is indifferent to moves, falls as the port deletes functions, and
# still stops new code from adding a long one. The ratchet is scripts/lib/ratchet.py: the baseline
# `scripts/check-fn-length.baseline.tsv` holds `crate<TAB>count` for the crates with a non-zero count; a rise fails, a
# fall that is not written back fails (`--update-baseline`), and the tree's baseline is compared with the merge base's,
# so a raise needs an owner grant (a `# raised: row N` note against a row at the base whose front matter says
# `js-grant: long_fns=<n>`).
#
# Fix a red run: split the function, or move the branching decision into a pure function that returns an outcome.
#
# A cargo gate in effect: it builds the table tool when the binary is older than its sources (the same workspace member
# as `public-api`, `--release`, offline first), so it needs an absolute, isolated CARGO_TARGET_DIR (run-gates.sh sets it).
#
# Usage: CARGO_TARGET_DIR=/abs/dir scripts/check-fn-length.sh [--report | --table FILE | --update-baseline [--allow-raise "row N reason"] | --self-test]
#   --report            the long functions, one per line: crate, file:line, length, kind, path
#   --table FILE        write the item table of the tree to FILE and exit
#   --update-baseline   lock a fall in (a raise needs --allow-raise and a grant at the base)
#   --self-test         a synthetic workspace (components, tests and a long function) counts as stated; a copy of the real
#                       sources plus one planted long non-component function is red against the baseline and green without it
# Environment: RATCHET_BASE_REF pins the merge base, RATCHET_NO_BASE=1 skips that half, RATCHET_REQUIRE_BASE=1 makes
# "no base" red (scripts/lib/ratchet.py).
# Exit status: 0 clean; 1 a count rose, fell unwritten or is stale; 2 bad usage, a build failure or a broken self-test.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
case "${1:-}" in
    -h|--help) sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
esac
case "${CARGO_TARGET_DIR:-}" in
    /*) ;;
    *) echo "check-fn-length: CARGO_TARGET_DIR must be set to an absolute, isolated dir" >&2; exit 2 ;;
esac
export CARGO_TARGET_DIR

MEMBER=scripts/attr-spread-collision-checker
BIN="$CARGO_TARGET_DIR/release/item-table"
stale=0
if [ ! -x "$BIN" ]; then stale=1
elif [ -n "$(find "$MEMBER/src" "$MEMBER/Cargo.toml" Cargo.toml Cargo.lock -newer "$BIN" -print -quit)" ]; then stale=1; fi
if [ "$stale" = 1 ]; then
    echo "check-fn-length: building item-table..." >&2
    if ! cargo build --release --offline -p attr-spread-collision-checker --bin item-table >&2; then
        cargo build --release -p attr-spread-collision-checker --bin item-table >&2 \
            || { echo "check-fn-length: could not build the table tool, offline or online" >&2; exit 2; }
    fi
fi
[ -x "$BIN" ] || { echo "check-fn-length: built but $BIN is not there" >&2; exit 2; }
export ITEM_TABLE_BIN="$BIN"

exec python3 -I - "$@" <<'PYEOF'
import collections
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.getcwd()
sys.path.insert(0, os.path.join(HERE, "scripts", "lib"))
from ratchet import Ratchet, selftest_env  # noqa: E402

GATE = "check-fn-length"
BASELINE = "scripts/check-fn-length.baseline.tsv"
COLUMNS = ("long_fns",)
LIMIT = 70
CRATES = ("primitives", "cli", "decision-kernel")  # the crates of row 533's count; the table covers every member
COUNTED = ("pure", "effectful", "hook", "unknown")
BIN = os.environ["ITEM_TABLE_BIN"]
ADVICE = ("Split the function or pull its branching decision into a pure function that returns an outcome; a baseline "
          "raise needs a grant row from the owner (scripts/lib/ratchet.py).")


def table(root, out):
    r = subprocess.run([BIN, "--root", root, "--out", out], capture_output=True, text=True)
    if r.returncode:
        print(f"{GATE}: the table tool failed:\n{r.stderr}", file=sys.stderr)
        sys.exit(2)
    rows = []
    with open(out, encoding="utf-8") as f:
        for ln in f.read().split("\n"):
            if ln and not ln.startswith("#"):
                rows.append(ln.split("\t"))
    return rows


def long_rows(rows):
    return [r for r in rows if r[0] in CRATES and r[5] in COUNTED and int(r[4]) > LIMIT]


def measure(root):
    with tempfile.TemporaryDirectory(prefix="fn-length.") as tmp:
        rows = table(root, os.path.join(tmp, "table.tsv"))
    return rows, {c: {"long_fns": n} for c, n in collections.Counter(r[0] for r in long_rows(rows)).items()}


def ratchet(root="."):
    return Ratchet(GATE, BASELINE, COLUMNS, root=root, total=lambda c: c["long_fns"], advice=ADVICE)


def cmd_check():
    _, measured = measure(HERE)
    rep = ratchet().check(measured)
    text = ratchet().format(rep)
    if rep.errors:
        print(text, file=sys.stderr)
        print(f"{GATE}: FAIL -- {len(rep.errors)} problem(s). {ADVICE}", file=sys.stderr)
        return 1
    if text:
        print(text)
    print(f"{GATE}: OK ({sum(c['long_fns'] for c in measured.values())} non-component functions over {LIMIT} lines: "
          + ", ".join(f"{k} {v['long_fns']}" for k, v in sorted(measured.items())) + ")")
    return 0


def cmd_report():
    rows, _ = measure(HERE)
    for r in sorted(long_rows(rows), key=lambda r: (r[0], -int(r[4]))):
        print(f"{r[0]}\t{r[1]}:{r[2]}\t{r[4]}\t{r[5]}\t{r[6]}")
    return 0


def cmd_update(reason):
    _, measured = measure(HERE)
    errors, wrote = ratchet().update(measured, reason)
    for e in errors:
        print(e, file=sys.stderr)
    if wrote:
        print(f"{GATE}: wrote {BASELINE} ({len(measured)} crates)")
    return 0 if wrote else 1


def long_fn(name, attrs=""):
    return f"{attrs}\nfn {name}() {{\n" + "    let _ = 1;\n" * 70 + "}\n"


def self_test():
    fails = []
    with tempfile.TemporaryDirectory(prefix="fn-length-st.") as tmp:
        # a synthetic workspace: one counted function, a component, a test and a short function
        ws = os.path.join(tmp, "ws")
        os.makedirs(os.path.join(ws, "primitives", "src"))
        with open(os.path.join(ws, "Cargo.toml"), "w") as f:
            f.write('[workspace]\nmembers = [\n    "primitives",\n]\n')
        src = (long_fn("long_plain") + long_fn("long_component", "#[component]") + long_fn("long_test", "#[test]")
               + "fn short() {}\n#[cfg(test)]\nmod t {\n" + long_fn("long_in_test_mod") + "}\n")
        with open(os.path.join(ws, "primitives", "src", "lib.rs"), "w") as f:
            f.write(src)
        _, got = measure(ws)
        if got != {"primitives": {"long_fns": 1}}:
            fails.append(f"synthetic workspace: want {{primitives: 1}}, got {got}")
        # a copy of the real sources: unchanged is green against the baseline, one planted long function is red
        real = os.path.join(tmp, "real")
        os.makedirs(os.path.join(real, "scripts"))
        shutil.copy("Cargo.toml", real)
        for member in ("primitives", "cli"):
            shutil.copytree(os.path.join(HERE, member), os.path.join(real, member),
                            ignore=shutil.ignore_patterns("node_modules", "target", "tests"))
        shutil.copy(BASELINE, os.path.join(real, BASELINE))
        # members the copy lacks are left out of the copy's Cargo.toml
        with open(os.path.join(real, "Cargo.toml"), "w") as f:
            f.write('[workspace]\nmembers = [\n    "primitives",\n    "cli",\n]\n')
        with selftest_env(RATCHET_NO_BASE="1"):
            _, base = measure(real)
            rep = Ratchet(GATE, BASELINE, COLUMNS, root=real).check(base)
            if rep.errors:
                fails.append("the unchanged copy is not green: " + "; ".join(rep.errors))
            with open(os.path.join(real, "primitives", "src", "lib.rs"), "a") as f:
                f.write(long_fn("planted_long_function"))
            _, planted = measure(real)
            rep = Ratchet(GATE, BASELINE, COLUMNS, root=real).check(planted)
            if not rep.errors:
                fails.append("a planted long non-component function is not red")
            elif planted["primitives"]["long_fns"] != base["primitives"]["long_fns"] + 1:
                fails.append(f"the planted function moved primitives by {planted['primitives']['long_fns'] - base['primitives']['long_fns']}, not 1")
    if fails:
        for m in fails:
            print(f"{GATE} --self-test: {m}", file=sys.stderr)
        return 2
    print(f"{GATE} --self-test: OK (components, tests and short functions are out; a planted long function is red)")
    return 0


def main(argv):
    if not argv:
        return cmd_check()
    if argv == ["--report"]:
        return cmd_report()
    if argv == ["--self-test"]:
        return self_test()
    if len(argv) == 2 and argv[0] == "--table":
        table(HERE, argv[1])
        return 0
    if argv[0] == "--update-baseline":
        if len(argv) == 1:
            return cmd_update(None)
        if len(argv) == 3 and argv[1] == "--allow-raise":
            return cmd_update(argv[2])
    print("usage: check-fn-length.sh [--report|--table FILE|--self-test|--update-baseline [--allow-raise \"row N reason\"]]", file=sys.stderr)
    return 2


sys.exit(main(sys.argv[1:]))
PYEOF
