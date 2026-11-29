#!/usr/bin/env bash
#
# check-core-purity.sh   (backlog row 542, addition 1: outcome functions live in declared core modules)
#
# The declared core modules stay pure: every non-test function of a module listed in `scripts/check-core-purity.core.tsv` must be `pure` in the generated item table of the workspace, and a function that is effectful, a hook, a component or unknown fails the gate by name with the reason the table gives (the effect token, or the call it cannot resolve). The table is the one `scripts/check-fn-length.sh` reads (scripts/attr-spread-collision-checker/src/bin/item-table.rs: a `syn` walk over every `.rs` file of every workspace member, written fresh on every run and never committed); a function is `pure` only when every call site of its body resolves to a pure function of the workspace or to an allow-listed std item, so a Signal read, a runtime call, a context lookup or a call through a closure all turn the module red. Test code is out of the table's `pure` question (kind `test`).
#
# The list is a TSV of `path<TAB>reason<TAB>row`; a path is a file, or a directory when it ends in `/`. An entry that matches no function is stale and red, an entry with no reason or with a row that does not exist is red, and there is no exception list: a function that cannot be pure moves out of the module (the handler that applies an outcome is the shell, the function that decides it is the core).
#
# Fix a red run: move the effect (the read, the call, the hook) out to the handler and pass its result in as a parameter, or split the function so the decision stays in the module.
#
# A cargo gate in effect: it builds the table tool when the binary is older than its sources (the same workspace member as `public-api`, `--release`, offline first), so it needs an absolute, isolated CARGO_TARGET_DIR (run-gates.sh sets it).
#
# Usage: CARGO_TARGET_DIR=/abs/dir scripts/check-core-purity.sh [--report | --self-test]
#   --report      every function of the declared modules, one per line: kind, file:line, path, reasons
#   --self-test   a scratch copy of the real sources is green as it is and red, naming the function and its reason, once a
#                 Signal read, a runtime call and a hook are added to the first declared module; a synthetic workspace
#                 pins the stale-entry and unknown-call rules
# Exit status: 0 clean; 1 a declared function is not pure or the list is wrong; 2 bad usage, a build failure or a broken self-test.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
case "${1:-}" in
    -h|--help) sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
esac
case "${CARGO_TARGET_DIR:-}" in
    /*) ;;
    *) echo "check-core-purity: CARGO_TARGET_DIR must be set to an absolute, isolated dir" >&2; exit 2 ;;
esac
export CARGO_TARGET_DIR

MEMBER=scripts/attr-spread-collision-checker
BIN="$CARGO_TARGET_DIR/release/item-table"
stale=0
if [ ! -x "$BIN" ]; then stale=1
elif [ -n "$(find "$MEMBER/src" "$MEMBER/Cargo.toml" Cargo.toml Cargo.lock -newer "$BIN" -print -quit)" ]; then stale=1; fi
if [ "$stale" = 1 ]; then
    echo "check-core-purity: building item-table..." >&2
    if ! cargo build --release --offline -p attr-spread-collision-checker --bin item-table >&2; then
        cargo build --release -p attr-spread-collision-checker --bin item-table >&2 \
            || { echo "check-core-purity: could not build the table tool, offline or online" >&2; exit 2; }
    fi
fi
[ -x "$BIN" ] || { echo "check-core-purity: built but $BIN is not there" >&2; exit 2; }
export ITEM_TABLE_BIN="$BIN"

exec python3 -I - "$@" <<'PYEOF'
import glob
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.getcwd()
GATE = "check-core-purity"
LIST = "scripts/check-core-purity.core.tsv"
BIN = os.environ["ITEM_TABLE_BIN"]
# table columns: crate file line end_line length kind path cfg body_cfg reasons
FILE, LINE, KIND, PATH, REASONS = 1, 2, 5, 6, 9
SKIPPED = ("test",)


def table(root):
    with tempfile.TemporaryDirectory(prefix="core-purity.") as tmp:
        out = os.path.join(tmp, "table.tsv")
        r = subprocess.run([BIN, "--root", root, "--out", out], capture_output=True, text=True)
        if r.returncode:
            print(f"{GATE}: the table tool failed:\n{r.stderr}", file=sys.stderr)
            sys.exit(2)
        with open(out, encoding="utf-8") as f:
            return [ln.split("\t") for ln in f.read().split("\n") if ln and not ln.startswith("#")]


def declared(root):
    """(path, reason, row) of every entry, and the problems of the list."""
    entries, problems = [], []
    with open(os.path.join(root, LIST), encoding="utf-8") as f:
        for n, ln in enumerate(f.read().split("\n"), 1):
            if not ln or ln.startswith("#"):
                continue
            cols = ln.split("\t")
            if len(cols) != 3 or not all(c.strip() for c in cols):
                problems.append(f"{LIST}:{n}: want `path<TAB>reason<TAB>row`, got {len(cols)} column(s)")
                continue
            path, reason, row = (c.strip() for c in cols)
            if not row.isdigit() or not glob.glob(os.path.join(root, "dev-docs", "backlog", "**", f"{row}-*.md"), recursive=True):
                problems.append(f"{LIST}:{n}: `{row}` is not a backlog row")
            entries.append((path, reason, row))
    return entries, problems


def inside(path, entry):
    return path.startswith(entry) if entry.endswith("/") else path == entry


def check(root):
    """(errors, rows): the problems of the list and the non-pure functions of the declared modules."""
    entries, errors = declared(root)
    rows = table(root)
    seen = []
    for path, _, _ in entries:
        mine = [r for r in rows if inside(r[FILE], path) and r[KIND] not in SKIPPED]
        if not mine:
            errors.append(f"{LIST}: `{path}` holds no non-test function (a stale or misspelled entry)")
        seen += mine
    for r in sorted(seen, key=lambda r: (r[FILE], int(r[LINE]))):
        if r[KIND] != "pure":
            why = r[REASONS] if len(r) > REASONS and r[REASONS] else "no effect token; a call the table cannot resolve"
            errors.append(f"{r[FILE]}:{r[LINE]}: `{r[PATH]}` is {r[KIND].upper()} in a core module ({why})")
    return errors, seen


def cmd_check():
    errors, seen = check(HERE)
    if errors:
        for e in errors:
            print(e, file=sys.stderr)
        print(f"{GATE}: FAIL -- {len(errors)} problem(s). Move the effect out to the handler and pass its result in; "
              f"the list has no exceptions.", file=sys.stderr)
        return 1
    print(f"{GATE}: OK ({len(seen)} functions in {len(declared(HERE)[0])} declared core module(s), all pure)")
    return 0


def cmd_report():
    _, seen = check(HERE)
    for r in seen:
        print(f"{r[KIND]}\t{r[FILE]}:{r[LINE]}\t{r[PATH]}\t{r[REASONS] if len(r) > REASONS else ''}")
    return 0


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)


def self_test():
    fails = []
    with tempfile.TemporaryDirectory(prefix="core-purity-st.") as tmp:
        # a synthetic workspace: stale entries, an unknown call and a pure function with a test
        ws = os.path.join(tmp, "ws")
        write(os.path.join(ws, "Cargo.toml"), '[workspace]\nmembers = [\n    "primitives",\n]\n')
        write(os.path.join(ws, "dev-docs", "backlog", "7-x.md"), "---\nid: 7\n---\n")
        write(os.path.join(ws, "primitives", "src", "core.rs"),
              "pub fn add(a: i32, b: i32) -> i32 { a + b }\n"
              "pub fn calls_unknown(f: impl Fn() -> i32) -> i32 { f() }\n"
              "#[cfg(test)]\nmod t { fn effectful_test(s: Signal<i32>) -> i32 { s() } }\n")
        write(os.path.join(ws, LIST), "primitives/src/core.rs\tfixture\t7\nprimitives/src/gone.rs\tfixture\t7\nprimitives/src/core.rs\tfixture\t999\n")
        errors, _ = check(ws)
        text = "\n".join(errors)
        for want in ("`calls_unknown` is UNKNOWN", "gone.rs` holds no non-test function", "`999` is not a backlog row"):
            if want not in text:
                fails.append(f"synthetic workspace: no problem containing {want!r}; got {errors}")
        if "`add`" in text or "effectful_test" in text:
            fails.append(f"synthetic workspace: a pure function or a test is flagged: {errors}")
        # a copy of the real sources: green as it is, red once effects are added to the first declared module
        entries, problems = declared(HERE)
        if problems or not entries:
            fails.append(f"the declared list is not clean: {problems or 'empty'}")
        else:
            real = os.path.join(tmp, "real")
            os.makedirs(real)
            shutil.copy("Cargo.toml", real)
            for member in ("primitives", "cli"):
                shutil.copytree(os.path.join(HERE, member), os.path.join(real, member),
                                ignore=shutil.ignore_patterns("node_modules", "target", "tests"))
            write(os.path.join(real, "Cargo.toml"), '[workspace]\nmembers = [\n    "primitives",\n    "cli",\n]\n')
            os.makedirs(os.path.join(real, "scripts"))
            shutil.copy(LIST, os.path.join(real, LIST))
            shutil.copytree(os.path.join(HERE, "dev-docs", "backlog"), os.path.join(real, "dev-docs", "backlog"))
            errors, _ = check(real)
            if errors:
                fails.append("the unchanged copy is not green: " + "; ".join(errors))
            target = os.path.join(real, entries[0][0])
            if target.endswith("/"):
                target = sorted(glob.glob(os.path.join(target, "**", "*.rs"), recursive=True))[0]
            with open(target, "a", encoding="utf-8") as f:
                f.write("\npub(crate) fn planted_signal_read(s: Signal<i32>) -> i32 {\n    s()\n}\n"
                        "pub(crate) fn planted_runtime_call() {\n    spawn(async {});\n}\n"
                        "pub(crate) fn planted_hook() -> Signal<i32> {\n    use_signal(|| 0)\n}\n")
            errors, _ = check(real)
            text = "\n".join(errors)
            for name in ("planted_signal_read", "planted_runtime_call", "planted_hook"):
                if f"`{name}`" not in text:
                    fails.append(f"a planted {name} is not red; got {errors}")
    if fails:
        for m in fails:
            print(f"{GATE} --self-test: {m}", file=sys.stderr)
        return 2
    print(f"{GATE} --self-test: OK (a Signal read, a runtime call and a hook added to a core module are red by name; "
          f"stale entries and unknown calls are red; tests and pure functions are not flagged)")
    return 0


def main(argv):
    if not argv:
        return cmd_check()
    if argv == ["--report"]:
        return cmd_report()
    if argv == ["--self-test"]:
        return self_test()
    print("usage: check-core-purity.sh [--report|--self-test]", file=sys.stderr)
    return 2


sys.exit(main(sys.argv[1:]))
PYEOF
