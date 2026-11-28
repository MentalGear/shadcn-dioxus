#!/usr/bin/env bash
#
# check-duplicates.sh   (backlog row 542, addition 2)
#
# Cross-file code duplicates only shrink: the NUMBER of pairs of files, per crate, that share a run of 80 identical tokens can
# only fall. The tool is scripts/attr-spread-collision-checker/src/bin/dupes.rs, the maximal-token-run method of the
# row's evaluation (PMD-CPD): a `proc_macro2` lexer (exact for Rust, including inside `rsx!`), no comments, doc comments
# or test code, identifiers and literals kept (exact mode, the type-1 clones that change together), a window of 40 tokens
# hashed at every position and merged into maximal runs of at least 80 tokens. Pairs inside one file are reported by
# `--report` but not counted. Crates: `primitives`, `cli` and `decision-kernel` (the crates of `check-fn-length`).
#
# A count, not pair names: the JavaScript-to-Rust port (row 434) and the merges of row 528 rewrite and move code, and a
# named baseline would need a grant at every move. The ratchet is scripts/lib/ratchet.py: the baseline
# `scripts/check-duplicates.baseline.tsv` holds `crate<TAB>dup_pairs` for the crates with a non-zero count; a rise
# fails, a fall that is not written back fails (`--update-baseline`), and the tree's baseline is compared with the merge
# base's, so a raise needs an owner grant (a `# raised: row N` note against a row at the base whose front matter says
# `js-grant: dup_pairs=<n>`).
#
# Fix a red run: extract the shared block into one function, component or hook that both files call (`--report` names
# the pairs with their line ranges); do not edit one copy to make the tokens differ.
#
# A cargo gate in effect: it builds the tool when the binary is older than its sources (the workspace member of
# `item-table`, `--release`, offline first), so it needs an absolute, isolated CARGO_TARGET_DIR (run-gates.sh sets it).
#
# Usage: CARGO_TARGET_DIR=/abs/dir scripts/check-duplicates.sh [--report | --update-baseline [--allow-raise "row N reason"] | --self-test]
#   --report            every pair of the three crates, longest first: crate, cross|inside, tokens, fileA:lines, fileB:lines
#   --update-baseline   lock a fall in (a raise needs --allow-raise and a grant at the base)
#   --self-test         a synthetic workspace counts as stated; a scratch copy of the real sources is green against the
#                       baseline and red once one block is planted in two files of it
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
    *) echo "check-duplicates: CARGO_TARGET_DIR must be set to an absolute, isolated dir" >&2; exit 2 ;;
esac
export CARGO_TARGET_DIR

MEMBER=scripts/attr-spread-collision-checker
BIN="$CARGO_TARGET_DIR/release/dupes"
stale=0
if [ ! -x "$BIN" ]; then stale=1
elif [ -n "$(find "$MEMBER/src" "$MEMBER/Cargo.toml" Cargo.toml Cargo.lock -newer "$BIN" -print -quit)" ]; then stale=1; fi
if [ "$stale" = 1 ]; then
    echo "check-duplicates: building dupes..." >&2
    if ! cargo build --release --offline -p attr-spread-collision-checker --bin dupes >&2; then
        cargo build --release -p attr-spread-collision-checker --bin dupes >&2 \
            || { echo "check-duplicates: could not build the tool, offline or online" >&2; exit 2; }
    fi
fi
[ -x "$BIN" ] || { echo "check-duplicates: built but $BIN is not there" >&2; exit 2; }
export DUPES_BIN="$BIN"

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

GATE = "check-duplicates"
BASELINE = "scripts/check-duplicates.baseline.tsv"
COLUMNS = ("dup_pairs",)
MIN_TOKENS = "80"
CRATES = ("primitives", "cli", "decision-kernel")  # the crates of check-fn-length; the tool reads any workspace member
BIN = os.environ["DUPES_BIN"]
ADVICE = ("Extract the shared block into one function, component or hook (`scripts/check-duplicates.sh --report` lists the "
          "pairs); a baseline raise needs a grant row from the owner (scripts/lib/ratchet.py).")


def pairs(root):
    r = subprocess.run([BIN, "--root", root, "--mode", "exact", "--min", MIN_TOKENS, "--crates", ",".join(CRATES)],
                       capture_output=True, text=True)
    if r.returncode:
        print(f"{GATE}: the dupes tool failed:\n{r.stderr}", file=sys.stderr)
        sys.exit(2)
    return [ln.split("\t") for ln in r.stdout.split("\n") if ln]


def measure(root):
    rows = pairs(root)
    return rows, {c: {"dup_pairs": n} for c, n in collections.Counter(r[0] for r in rows if r[1] == "cross").items()}


def ratchet(root="."):
    return Ratchet(GATE, BASELINE, COLUMNS, root=root, total=lambda c: c["dup_pairs"], advice=ADVICE)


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
    print(f"{GATE}: OK ({sum(c['dup_pairs'] for c in measured.values())} cross-file duplicate pairs of {MIN_TOKENS}+ tokens: "
          + ", ".join(f"{k} {v['dup_pairs']}" for k, v in sorted(measured.items())) + ")")
    return 0


def cmd_report():
    rows, _ = measure(HERE)
    for r in rows:
        print("\t".join(r))
    return 0


def cmd_update(reason):
    _, measured = measure(HERE)
    errors, wrote = ratchet().update(measured, reason)
    for e in errors:
        print(e, file=sys.stderr)
    if wrote:
        print(f"{GATE}: wrote {BASELINE} ({len(measured)} crates)")
    return 0 if wrote else 1


def block(tag, n=40):
    return "fn planted_%s() {\n%s}\n" % (tag, "".join(f"    let v{i} = source.read({i}, \"k{i}\");\n" for i in range(n)))


def self_test():
    fails = []
    with tempfile.TemporaryDirectory(prefix="duplicates-st.") as tmp:
        # a synthetic workspace: one cross-file copy, one copy inside a file, one copy in test code
        ws = os.path.join(tmp, "ws")
        os.makedirs(os.path.join(ws, "primitives", "src"))
        with open(os.path.join(ws, "Cargo.toml"), "w") as f:
            f.write('[workspace]\nmembers = [\n    "primitives",\n]\n')
        files = {"a.rs": block("one") + block("one"), "b.rs": block("one"),
                 "c.rs": "#[cfg(test)]\nmod t {\n" + block("two") + "}\n", "d.rs": "#[cfg(test)]\nmod t {\n" + block("two") + "}\n"}
        for name, text in files.items():
            with open(os.path.join(ws, "primitives", "src", name), "w") as f:
                f.write(text)
        rows, got = measure(ws)
        if got != {"primitives": {"dup_pairs": 2}}:
            fails.append(f"synthetic workspace: want {{primitives: 2}} (a/b and the second copy of a with b), got {got}")
        if not any(r[1] == "inside" for r in rows):
            fails.append("synthetic workspace: the copy inside a.rs is not reported as inside")
        # a scratch copy of the real sources: unchanged is green against the baseline, one planted block is red
        real = os.path.join(tmp, "real")
        os.makedirs(os.path.join(real, "scripts"))
        for member in CRATES:
            shutil.copytree(os.path.join(HERE, member), os.path.join(real, member),
                            ignore=shutil.ignore_patterns("node_modules", "target", "tests"))
        shutil.copy(BASELINE, os.path.join(real, BASELINE))
        with open(os.path.join(real, "Cargo.toml"), "w") as f:
            f.write('[workspace]\nmembers = [\n' + "".join(f'    "{m}",\n' for m in CRATES) + ']\n')
        with selftest_env(RATCHET_NO_BASE="1"):
            _, base = measure(real)
            rep = Ratchet(GATE, BASELINE, COLUMNS, root=real).check(base)
            if rep.errors:
                fails.append("the unchanged copy is not green: " + "; ".join(rep.errors))
            for name in ("lib.rs", "bridge/mod.rs"):
                with open(os.path.join(real, "primitives", "src", name), "a") as f:
                    f.write("\n" + block("planted"))
            _, planted = measure(real)
            rep = Ratchet(GATE, BASELINE, COLUMNS, root=real).check(planted)
            moved = planted.get("primitives", {}).get("dup_pairs", 0) - base.get("primitives", {}).get("dup_pairs", 0)
            if not rep.errors:
                fails.append("one planted cross-file copy is not red")
            elif moved != 1:
                fails.append(f"the planted copy moved primitives by {moved}, not 1")
    if fails:
        for m in fails:
            print(f"{GATE} --self-test: {m}", file=sys.stderr)
        return 2
    print(f"{GATE} --self-test: OK (a cross-file copy counts, a copy inside one file and in test code do not; a planted copy is red)")
    return 0


def main(argv):
    if not argv:
        return cmd_check()
    if argv == ["--report"]:
        return cmd_report()
    if argv == ["--self-test"]:
        return self_test()
    if argv[0] == "--update-baseline":
        if len(argv) == 1:
            return cmd_update(None)
        if len(argv) == 3 and argv[1] == "--allow-raise":
            return cmd_update(argv[2])
    print("usage: check-duplicates.sh [--report|--self-test|--update-baseline [--allow-raise \"row N reason\"]]", file=sys.stderr)
    return 2


sys.exit(main(sys.argv[1:]))
PYEOF
