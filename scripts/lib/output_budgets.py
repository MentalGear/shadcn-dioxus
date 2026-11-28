"""The body of scripts/check-output-budgets.sh (backlog row 532; the header of that script is the documentation).

Measures the CSS bytes per page of a built site, runs the hydration measurement, and holds both against their ratchet tables.
Standard library only; the ratchet is scripts/lib/ratchet.py.
"""
import json
import math
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ratchet import Ratchet  # noqa: E402

GATE = "check-output-budgets"
CSS_TSV = "scripts/check-output-budgets.css.budgets.tsv"
HYD_TSV = "scripts/check-output-budgets.hydration.budgets.tsv"
HYDRATION_PAGES = ["/", "/component/button/", "/component/dialog/", "/component/combobox/", "/component/sidebar/",
                   "/component/data_table/"]
HYD_STEP_MS = 50          # a ceiling is rounded up to this
HYD_MARGIN = 1.25         # ceiling = slowest observed sample over every calibration run x this, rounded up to HYD_STEP_MS
CSS_ADVICE = ("a page's stylesheet grows only by a grant: ask the owner for a `js-grant: bytes=<n>` row at the merge base "
              "(n at least the summed raise over the pages), or shrink the CSS and run --update-baseline")
HYD_ADVICE = ("a hydration ceiling rises only by a grant: ask the owner for a `js-grant: value=<n>` row at the merge base "
              "(n at least the raise in ms, summed over the pages), or make hydration faster")

LINK = re.compile(r"<link\b[^>]*>", re.I)
STYLE = re.compile(r"<style\b[^>]*>(.*?)</style>", re.I | re.S)


def attr(tag, name):
    m = re.search(r"""\b%s\s*=\s*("([^"]*)"|'([^']*)'|([^\s>]+))""" % name, tag, re.I)
    return None if not m else (m.group(2) if m.group(2) is not None else m.group(3) if m.group(3) is not None else m.group(4))


def page_css_bytes(site, html_path):
    """Bytes of the stylesheets one page loads: files its stylesheet links name, plus inline <style> text."""
    html = html_path.read_text(encoding="utf-8", errors="replace")
    total, problems = 0, []
    for tag in LINK.findall(html):
        rel = (attr(tag, "rel") or "").lower().split()
        href = attr(tag, "href")
        if "stylesheet" not in rel or not href:
            continue
        if re.match(r"^[a-z][a-z0-9+.-]*:|^//", href, re.I):
            continue  # a remote sheet is not in the site; check-demo-remote-assets owns that
        rel_path = href.split("?")[0].split("#")[0].lstrip("/")
        f = site / rel_path
        if not f.is_file():
            problems.append(f"{html_path.relative_to(site)}: stylesheet {href} is not in the site")
            continue
        total += f.stat().st_size
    for m in STYLE.finditer(html):
        total += len(m.group(1).encode("utf-8"))
    return total, problems


def measure_css(site):
    """{page: {"bytes": n}} for every `index.html` of the site, and the problems found while reading."""
    site = Path(site)
    out, problems = {}, []
    for p in sorted(site.rglob("index.html")):
        n, probs = page_css_bytes(site, p)
        problems += probs
        out[str(p.relative_to(site)).replace(os.sep, "/")] = {"bytes": n}
    return out, problems


def css_ratchet(root="."):
    return Ratchet(GATE + " css", CSS_TSV, ("bytes",), root=root, advice=CSS_ADVICE)


def hyd_ratchet(root="."):
    return Ratchet(GATE + " hydration", HYD_TSV, ("value",), root=root, advice=HYD_ADVICE)


def table_rows(R):
    """The tree's table as {page: counts}, plus the parse problems; ({}, [...]) when the file is missing."""
    text = R._tree_text()
    if text is None:
        return {}, [f"{R.baseline} is missing (--update-baseline / --update-hydration writes it)"]
    rows, _, problems = R.parse(text)
    return {p: c for p, (c, _) in rows.items()}, problems


def static_half(css_root=".", hyd_root="."):
    """Both tables parse, the hydration table names the fixed page set, and every raise against the base is granted."""
    errors, notes = [], []
    for R, own_pages in ((css_ratchet(css_root), None), (hyd_ratchet(hyd_root), HYDRATION_PAGES)):
        rows, problems = table_rows(R)
        errors += problems
        if problems and not rows:
            continue
        if own_pages is not None and sorted(rows) != sorted(own_pages):
            errors.append(f"{R.baseline}: the rows are {sorted(rows)}, the fixed page set is {sorted(own_pages)}")
        if own_pages is None and not rows:
            errors.append(f"{R.baseline}: no rows")
        rep = R.check(rows)
        errors += rep.errors
        text = R.format(type("Rep", (), {"raises": rep.raises, "inherited": rep.inherited, "notes": rep.notes,
                                         "errors": []})())
        if text:
            notes.append(text)
    return errors, notes


def css_half(site, css_root="."):
    measured, problems = measure_css(site)
    if not measured:
        return [f"{site}: no index.html found: not a built site"], [], measured
    R = css_ratchet(css_root)
    rep = R.check(measured)
    errors = problems + rep.errors
    notes = [R.format(type("Rep", (), {"raises": rep.raises, "inherited": rep.inherited, "notes": rep.notes,
                                       "errors": []})())]
    rows, _ = table_rows(R)
    over = sum(max(0, measured.get(p, {"bytes": 0})["bytes"] - rows.get(p, {"bytes": 0})["bytes"]) for p in measured)
    if over:
        errors.append(f"{GATE}: the pages are {over} B over their budgets in sum: a grant of `bytes={over}` at the merge base covers it")
    return errors, notes, measured


def ceiling(samples_over_runs):
    worst = max(samples_over_runs)
    return int(math.ceil(worst * HYD_MARGIN / HYD_STEP_MS) * HYD_STEP_MS)


def hydration_verdict(measurement, hyd_root="."):
    """Errors for every page whose median is above its ceiling (or that the measurement lacks)."""
    rows, problems = table_rows(hyd_ratchet(hyd_root))
    errors = list(problems)
    for page in HYDRATION_PAGES:
        got = measurement.get("pages", {}).get(page)
        want = rows.get(page, {}).get("value")
        if want is None:
            errors.append(f"{HYD_TSV}: no ceiling for {page}")
        elif not got or not got.get("samples"):
            errors.append(f"hydration {page}: no samples")
        elif got["median"] > want:
            errors.append(f"hydration {page}: median {got['median']} ms is over the ceiling {want} ms "
                          f"(samples {got['samples']}). {HYD_ADVICE}")
    return errors


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def run_hydration(site, runs, delay_ms):
    """Serves the site the way Pages does and loads the six pages; returns the measurement document."""
    site = Path(site).resolve()
    subprocess.run(["scripts/emit-404.sh", str(site)], check=True, stdout=subprocess.DEVNULL)
    port = free_port()
    server = subprocess.Popen([sys.executable, "-I", "scripts/serve-spa.py", str(site), str(port)],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL)
    try:
        for _ in range(100):
            try:
                socket.create_connection(("127.0.0.1", port), timeout=0.2).close()
                break
            except OSError:
                time.sleep(0.1)
        cmd = ["node", "playwright/tools/measure-hydration.mjs", "--base", f"http://127.0.0.1:{port}",
               "--runs", str(runs), "--pages", ",".join(HYDRATION_PAGES)]
        if delay_ms:
            cmd += ["--hook-delay-ms", str(delay_ms)]
        p = subprocess.run(cmd, capture_output=True, text=True)
        if p.returncode != 0:
            raise RuntimeError(f"measure-hydration failed: {p.stderr.strip()[-800:]}")
        return json.loads(p.stdout)
    finally:
        server.terminate()


def self_test():
    failures = []

    def expect(name, errs, red):
        if bool(errs) != red:
            failures.append(f"{name}: expected {'red' if red else 'green'}, got {errs[:2]}")

    saved = {k: os.environ.get(k) for k in ("RATCHET_NO_BASE", "RATCHET_REQUIRE_BASE")}
    os.environ.pop("RATCHET_REQUIRE_BASE", None)
    os.environ["RATCHET_NO_BASE"] = "1"
    tmp = tempfile.mkdtemp()
    try:
        site = Path(tmp) / "site"
        (site / "assets").mkdir(parents=True)
        (site / "component" / "x").mkdir(parents=True)
        (site / "assets" / "a.css").write_text("a{color:red}\n")
        (site / "assets" / "b.css").write_text("b{color:blue}\n")
        (site / "index.html").write_text('<head><link rel="stylesheet" href="/assets/a.css?v=1"><style>i{}</style></head>')
        (site / "component" / "x" / "index.html").write_text(
            '<head><link rel="stylesheet" href="/assets/a.css"><link rel="stylesheet" href="/assets/b.css"></head>')
        want = {"index.html": {"bytes": 13 + 3}, "component/x/index.html": {"bytes": 13 + 14}}
        got, probs = measure_css(site)
        if got != want or probs:
            failures.append(f"measure_css: {got} {probs}")
        root = Path(tmp) / "root"
        (root / "scripts").mkdir(parents=True)
        R = css_ratchet(str(root))
        errs, wrote = R.update(got)
        if errs or not wrote:
            failures.append(f"seed: {errs}")
        expect("css green on its own table", css_half(site, str(root))[0], False)
        (site / "assets" / "a.css").write_text("a{color:red}\n ")
        expect("css one byte over", css_half(site, str(root))[0], True)
        (site / "assets" / "a.css").write_text("a{color:red}\n")
        (site / "assets" / "b.css").write_text("b{}\n")
        expect("css shrank, drop unwritten", css_half(site, str(root))[0], True)
        (site / "assets" / "b.css").write_text("b{color:blue}\n")
        (site / "index.html").write_text('<head><link rel="stylesheet" href="/assets/gone.css"></head>')
        expect("css link to a file the site lacks", css_half(site, str(root))[0], True)
        # hydration table and verdict
        H = hyd_ratchet(str(root))
        errs, _ = H.update({p: {"value": 1000} for p in HYDRATION_PAGES})
        if errs:
            failures.append(f"seed hydration: {errs}")
        expect("static half green", static_half(str(root), str(root))[0], False)
        fast = {"pages": {p: {"samples": [700, 800, 900], "median": 800} for p in HYDRATION_PAGES}}
        slow = {"pages": {p: {"samples": [1700, 1800, 1900], "median": 1800} for p in HYDRATION_PAGES}}
        expect("hydration under the ceiling", hydration_verdict(fast, str(root)), False)
        expect("hydration delayed past the ceiling", hydration_verdict(slow, str(root)), True)
        missing = {"pages": {p: v for p, v in fast["pages"].items() if p != "/"}}
        expect("hydration page not measured", hydration_verdict(missing, str(root)), True)
        (root / HYD_TSV).write_text((root / HYD_TSV).read_text().replace("/component/dialog/", "/component/other/"))
        expect("hydration table names another page set", static_half(str(root), str(root))[0], True)
        if ceiling([800, 1000]) != 1250 or ceiling([801]) != 1050:
            failures.append(f"ceiling arithmetic: {ceiling([800, 1000])} {ceiling([801])}")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
        for k, v in saved.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
    for f in failures:
        print(f"{GATE}: self-test: {f}", file=sys.stderr)
    if failures:
        return 1
    print(f"{GATE}: self-test OK (CSS measured, one byte over red, unwritten drop red, missing sheet red; "
          "hydration ceiling, delayed run and page set red)")
    return 0


def main(argv):
    site = hydration = measure_only = False
    site_dir = None
    runs, delay, raise_reason, update_css, update_hyd = 7, 0, None, False, []
    args = list(argv)
    while args:
        a = args.pop(0)
        if a == "--site":
            site_dir = args.pop(0)
        elif a == "--hydration":
            hydration = True
        elif a == "--runs":
            runs = int(args.pop(0))
        elif a == "--hydration-delay-ms":
            delay = int(args.pop(0))
        elif a == "--allow-raise":
            raise_reason = args.pop(0)
        elif a == "--update-baseline":
            update_css = True
        elif a == "--update-hydration":
            while args and not args[0].startswith("--"):
                update_hyd.append(args.pop(0))
        elif a == "--measure":
            measure_only = True
        elif a == "--self-test":
            return self_test()
        else:
            print(f"{GATE}: unknown argument {a}", file=sys.stderr)
            return 2
    if update_hyd:
        samples = {p: [] for p in HYDRATION_PAGES}
        for f in update_hyd:
            doc = json.load(open(f))
            for p in HYDRATION_PAGES:
                samples[p] += doc["pages"][p]["samples"]
        errs, wrote = hyd_ratchet().update({p: {"value": ceiling(s)} for p, s in samples.items()}, raise_reason)
        for e in errs:
            print(e, file=sys.stderr)
        print(f"{GATE}: {'wrote ' + HYD_TSV if wrote else 'hydration table unchanged'}")
        return 1 if errs else 0
    if update_css:
        if not site_dir:
            print(f"{GATE}: --update-baseline needs --site <release public dir>", file=sys.stderr)
            return 2
        measured, problems = measure_css(site_dir)
        errs, wrote = css_ratchet().update(measured, raise_reason)
        for e in problems + errs:
            print(e, file=sys.stderr)
        print(f"{GATE}: {'wrote ' + CSS_TSV if wrote else 'css table unchanged'} ({len(measured)} pages)")
        return 1 if errs or problems else 0
    if measure_only:
        measured, problems = measure_css(site_dir)
        for p, c in measured.items():
            print(f"{p}\t{c['bytes']}")
        return 1 if problems else 0
    errors, notes = static_half()
    print(f"{GATE}: static half: both budget files read, the page set is fixed, raises against the base are granted")
    if site_dir:
        e, n, measured = css_half(site_dir)
        errors += e
        notes += n
        distinct = sorted({c["bytes"] for c in measured.values()})
        print(f"{GATE}: css: {len(measured)} pages, bytes {distinct[0]} to {distinct[-1]} ({len(distinct)} distinct)")
    else:
        print(f"{GATE}: measuring half not run (no --site: it needs a built release site; the deploy runs it)")
    if hydration:
        if not site_dir:
            print(f"{GATE}: --hydration needs --site <release public dir>", file=sys.stderr)
            return 2
        doc = run_hydration(site_dir, runs, delay)
        for page, v in doc["pages"].items():
            print(f"{GATE}: hydration {page}: min {v['min']} median {v['median']} max {v['max']} ms")
        errors += hydration_verdict(doc)
    for n in dict.fromkeys(notes):
        if n:
            print(n)
    if errors:
        for e in errors:
            print(e, file=sys.stderr)
        print(f"\n{GATE}: {len(errors)} problem(s). See the header of scripts/{GATE}.sh.", file=sys.stderr)
        return 1
    print(f"{GATE}: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
