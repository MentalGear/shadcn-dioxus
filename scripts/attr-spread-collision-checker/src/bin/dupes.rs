//! `dupes`: token-clone detection over the non-test Rust of the workspace, behind `scripts/check-duplicates.sh`
//! (backlog row 542, addition 2).
//!
//! The method is the PMD-CPD one of the row's evaluation (`dev-docs/research/vine-egraphs-sea-of-nodes-on-row-542-2026-11-20/`):
//! each file is lexed into tokens, a window of 40 tokens is hashed at every position, windows that occur at two or more
//! places are clone seeds, and the seeds of one pair of places at one offset are merged into a maximal run; a run of
//! at least `--min` tokens is one duplicate pair. The lexer is `proc_macro2`'s, so it is exact for Rust, including
//! inside `rsx! { .. }`, and comments are not tokens. Doc comments, `#[test]` items and `#[cfg(test)]` items are cut
//! from the token stream (the attribute and the item that follows it, up to its brace group or `;`); files under
//! `tests/`, named `tests.rs`, `*_tests.rs` or `test_support.rs` are skipped, as in `item-table`.
//!
//! Modes: `exact` keeps identifiers and literals (type-1 clones: two pieces of code that change together);
//! `renamed` maps every non-keyword identifier to `I` and every literal to `L` (type-2 clones; it also reports shared
//! idioms).
//!
//! Usage: `dupes [--root <workspace dir>] [--mode exact|renamed] [--min <tokens>] [--crates a,b,..]`
//!   --root    the workspace root holding `Cargo.toml` with `members = [..]` (default `.`)
//!   --mode    `exact` (default) or `renamed`
//!   --min     the least run length in tokens (default 120)
//!   --crates  the members to read (default: every member); a pair is charged to the crate of its first file
//!
//! Output, one tab-separated line per pair, longest first: `crate  scope  tokens  fileA:from-to  fileB:from-to`,
//! where `scope` is `cross` (two files) or `inside` (one file). Exit status: 0 on success, 2 on an unreadable
//! source file or workspace.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;

use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

/// The window the seeds are hashed over; a run is at least this long.
const WINDOW: usize = 40;
/// A window that occurs at more places than this is boilerplate, not a seed.
const MAX_PLACES: usize = 20;

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Exact,
    Renamed,
}

/// One token: its text (normalised in `renamed` mode) and its source line.
struct Tok {
    text: String,
    line: usize,
}

fn is_test_attr(group: &proc_macro2::Group) -> bool {
    let inner: Vec<TokenTree> = group.stream().into_iter().collect();
    match inner.first() {
        Some(TokenTree::Ident(i)) if *i == "test" => inner.len() == 1,
        Some(TokenTree::Ident(i)) if *i == "cfg" => match inner.get(1) {
            Some(TokenTree::Group(g)) => mentions_test(g.stream()),
            _ => false,
        },
        _ => false,
    }
}

/// `cfg(test)` or `cfg(all(test, ..))`; `cfg(not(test))` is production code.
fn mentions_test(ts: TokenStream) -> bool {
    let toks: Vec<TokenTree> = ts.into_iter().collect();
    let mut i = 0;
    while i < toks.len() {
        match &toks[i] {
            TokenTree::Ident(id) if *id == "test" => return true,
            TokenTree::Ident(id) if *id == "not" => i += 1,
            TokenTree::Ident(id) if *id == "all" || *id == "any" => {
                if let Some(TokenTree::Group(g)) = toks.get(i + 1) {
                    if mentions_test(g.stream()) {
                        return true;
                    }
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    false
}

fn is_doc_attr(group: &proc_macro2::Group) -> bool {
    matches!(group.stream().into_iter().next(), Some(TokenTree::Ident(i)) if i == "doc")
}

fn is_hash(t: &TokenTree) -> bool {
    matches!(t, TokenTree::Punct(p) if p.as_char() == '#')
}

fn bracket(t: Option<&TokenTree>) -> Option<&proc_macro2::Group> {
    match t {
        Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Bracket => Some(g),
        _ => None,
    }
}

fn normalise(text: String, mode: Mode, is_ident: bool, is_literal: bool) -> String {
    if mode == Mode::Exact {
        return text;
    }
    if is_literal {
        "L".to_string()
    } else if is_ident && !KEYWORDS.contains(&text.as_str()) {
        "I".to_string()
    } else {
        text
    }
}

fn flatten(ts: TokenStream, mode: Mode, out: &mut Vec<Tok>) {
    let toks: Vec<TokenTree> = ts.into_iter().collect();
    let mut i = 0;
    while i < toks.len() {
        // an attribute: `#[doc ..]` is dropped, `#[test]` / `#[cfg(test)]` drops the item that follows it too
        if is_hash(&toks[i]) {
            if let Some(g) = bracket(toks.get(i + 1)) {
                if is_doc_attr(g) {
                    i += 2;
                    continue;
                }
                if is_test_attr(g) {
                    i += 2;
                    while i < toks.len() {
                        let end = match &toks[i] {
                            TokenTree::Group(g) => g.delimiter() == Delimiter::Brace,
                            TokenTree::Punct(p) => p.as_char() == ';',
                            _ => false,
                        };
                        i += 1;
                        if end {
                            break;
                        }
                    }
                    continue;
                }
            }
        }
        match &toks[i] {
            TokenTree::Group(g) => {
                let (open, close) = match g.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::None => ("", ""),
                };
                if !open.is_empty() {
                    out.push(Tok {
                        text: open.to_string(),
                        line: g.span_open().start().line,
                    });
                }
                flatten(g.stream(), mode, out);
                if !close.is_empty() {
                    out.push(Tok {
                        text: close.to_string(),
                        line: g.span_close().start().line,
                    });
                }
            }
            TokenTree::Ident(id) => {
                out.push(Tok {
                    text: normalise(id.to_string(), mode, true, false),
                    line: id.span().start().line,
                });
            }
            TokenTree::Literal(l) => {
                out.push(Tok {
                    text: normalise(l.to_string(), mode, false, true),
                    line: l.span().start().line,
                });
            }
            TokenTree::Punct(p) => {
                // a joint run (`::`, `=>`, `..=`) is one token
                let line = p.span().start().line;
                let mut text = p.as_char().to_string();
                let mut joint = p.spacing() == Spacing::Joint;
                while joint {
                    match toks.get(i + 1) {
                        Some(TokenTree::Punct(n)) => {
                            text.push(n.as_char());
                            joint = n.spacing() == Spacing::Joint;
                            i += 1;
                        }
                        _ => joint = false,
                    }
                }
                out.push(Tok { text, line });
            }
        }
        i += 1;
    }
}

fn lex(src: &str, mode: Mode) -> Result<Vec<Tok>, String> {
    let ts = TokenStream::from_str(src).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    flatten(ts, mode, &mut out);
    Ok(out)
}

/// A file whose own name or directory makes it test code, as in `item-table`.
fn is_test_path(rel_in_crate: &str) -> bool {
    let parts: Vec<&str> = rel_in_crate.split('/').collect();
    let file = parts.last().copied().unwrap_or("");
    parts.contains(&"tests")
        || file == "tests.rs"
        || file.ends_with("_tests.rs")
        || file == "test_support.rs"
}

fn members(root: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|e| format!("{}/Cargo.toml: {e}", root.display()))?;
    let start = text.find("members").ok_or("Cargo.toml has no `members`")?;
    let open = text[start..]
        .find('[')
        .ok_or("Cargo.toml `members` has no `[`")?
        + start;
    let close = text[open..]
        .find(']')
        .ok_or("Cargo.toml `members` has no `]`")?
        + open;
    Ok(text[open + 1..close]
        .split(',')
        .map(|s| s.trim().trim_matches('"').to_string())
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .collect())
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for e in entries {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if name == "target" || name == "node_modules" || name.starts_with('.') {
                continue;
            }
            rust_files(&p, out)?;
        } else if name.ends_with(".rs") {
            out.push(p);
        }
    }
    Ok(())
}

/// One reported pair.
#[derive(Debug, PartialEq, Eq)]
pub struct Pair {
    pub len: usize,
    pub file_a: usize,
    pub lines_a: (usize, usize),
    pub file_b: usize,
    pub lines_b: (usize, usize),
}

/// The maximal runs of at least `min` tokens over the files' token streams (indexes into `files`).
fn clone_pairs(files: &[Vec<Tok>], min: usize) -> Vec<Pair> {
    let ids: Vec<Vec<u32>> = {
        let mut intern: HashMap<&str, u32> = HashMap::new();
        files
            .iter()
            .map(|f| {
                f.iter()
                    .map(|t| {
                        let n = intern.len() as u32;
                        *intern.entry(t.text.as_str()).or_insert(n)
                    })
                    .collect()
            })
            .collect()
    };
    let mut index: HashMap<u64, Vec<(usize, usize)>> = HashMap::new();
    for (f, seq) in ids.iter().enumerate() {
        if seq.len() < WINDOW {
            continue;
        }
        for i in 0..=seq.len() - WINDOW {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for &t in &seq[i..i + WINDOW] {
                h = (h ^ u64::from(t)).wrapping_mul(0x0100_0000_01b3);
            }
            index.entry(h).or_default().push((f, i));
        }
    }
    // (file a, file b, offset a - offset b) -> the start positions in a
    let mut pairs: HashMap<(usize, usize, i64), Vec<usize>> = HashMap::new();
    for occ in index.values() {
        if occ.len() < 2 || occ.len() > MAX_PLACES {
            continue;
        }
        for a in 0..occ.len() {
            for b in a + 1..occ.len() {
                let (mut x, mut y) = (occ[a], occ[b]);
                if x > y {
                    std::mem::swap(&mut x, &mut y);
                }
                if x.0 == y.0 && y.1 - x.1 < WINDOW {
                    continue;
                }
                if ids[x.0][x.1..x.1 + WINDOW] != ids[y.0][y.1..y.1 + WINDOW] {
                    continue; // a hash collision
                }
                pairs
                    .entry((x.0, y.0, x.1 as i64 - y.1 as i64))
                    .or_default()
                    .push(x.1);
            }
        }
    }
    let mut runs = Vec::new();
    for ((fa, fb, off), mut starts) in pairs {
        starts.sort_unstable();
        starts.dedup();
        let mut run_start = starts[0];
        let mut prev = starts[0];
        for x in starts
            .iter()
            .skip(1)
            .map(|&x| Some(x))
            .chain(std::iter::once(None))
        {
            if let Some(x) = x {
                if x == prev + 1 {
                    prev = x;
                    continue;
                }
            }
            let len = prev - run_start + WINDOW;
            if len >= min {
                let ia = run_start;
                let ib = (run_start as i64 - off) as usize;
                if ib + len <= files[fb].len() {
                    runs.push(Pair {
                        len,
                        file_a: fa,
                        lines_a: (files[fa][ia].line, files[fa][ia + len - 1].line),
                        file_b: fb,
                        lines_b: (files[fb][ib].line, files[fb][ib + len - 1].line),
                    });
                }
            }
            if let Some(x) = x {
                run_start = x;
                prev = x;
            }
        }
    }
    runs.sort_by(|p, q| {
        q.len
            .cmp(&p.len)
            .then(p.file_a.cmp(&q.file_a))
            .then(p.lines_a.cmp(&q.lines_a))
            .then(p.file_b.cmp(&q.file_b))
            .then(p.lines_b.cmp(&q.lines_b))
    });
    runs
}

struct Source {
    krate: String,
    rel: String,
}

fn run(root: &Path, mode: Mode, min: usize, crates: &[String]) -> Result<String, String> {
    let mut sources: Vec<Source> = Vec::new();
    let mut toks: Vec<Vec<Tok>> = Vec::new();
    for member in members(root)? {
        if !crates.is_empty() && !crates.contains(&member) {
            continue;
        }
        let dir = root.join(&member);
        if !dir.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        rust_files(&dir, &mut files)?;
        for p in files {
            let rel_in_crate = p
                .strip_prefix(&dir)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            if is_test_path(&rel_in_crate) {
                continue;
            }
            let src = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            let t = lex(&src, mode).map_err(|e| format!("{}: {e}", p.display()))?;
            sources.push(Source {
                krate: member.clone(),
                rel: p
                    .strip_prefix(root)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .replace('\\', "/"),
            });
            toks.push(t);
        }
    }
    let mut out = String::new();
    for p in clone_pairs(&toks, min) {
        let (a, b) = (&sources[p.file_a], &sources[p.file_b]);
        let scope = if p.file_a == p.file_b {
            "inside"
        } else {
            "cross"
        };
        out.push_str(&format!(
            "{}\t{}\t{}\t{}:{}-{}\t{}:{}-{}\n",
            a.krate, scope, p.len, a.rel, p.lines_a.0, p.lines_a.1, b.rel, p.lines_b.0, p.lines_b.1
        ));
    }
    Ok(out)
}

fn main() -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut mode = Mode::Exact;
    let mut min = 120usize;
    let mut crates: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--root" => root = args.next().map(PathBuf::from).unwrap_or(root),
            "--mode" => match args.next().as_deref() {
                Some("exact") => mode = Mode::Exact,
                Some("renamed") => mode = Mode::Renamed,
                _ => {
                    eprintln!("dupes: --mode is exact or renamed");
                    return ExitCode::from(2);
                }
            },
            "--min" => {
                min = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(min)
                    .max(WINDOW)
            }
            "--crates" => {
                crates = args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect();
            }
            _ => {
                eprintln!("usage: dupes [--root <workspace dir>] [--mode exact|renamed] [--min <tokens>] [--crates a,b]");
                return ExitCode::from(2);
            }
        }
    }
    match run(&root, mode, min, &crates) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("dupes: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(n: usize, tag: &str) -> String {
        (0..n)
            .map(|i| format!("let v{i} = {tag}.get({i});\n"))
            .collect()
    }

    fn pairs(sources: &[&str], mode: Mode, min: usize) -> Vec<Pair> {
        let toks: Vec<Vec<Tok>> = sources.iter().map(|s| lex(s, mode).expect("lex")).collect();
        clone_pairs(&toks, min)
    }

    #[test]
    fn a_copy_in_two_files_is_one_cross_pair() {
        let a = format!("fn a() {{ {} }}", body(30, "x"));
        let b = format!("fn other() {{ {} }}", body(30, "x"));
        let got = pairs(&[&a, &b], Mode::Exact, 120);
        assert_eq!(got.len(), 1);
        assert_ne!(got[0].file_a, got[0].file_b);
        assert!(got[0].len >= 120);
    }

    #[test]
    fn distinct_code_is_no_pair() {
        let a = format!("fn a() {{ {} }}", body(30, "x"));
        let b = "fn b() { let q = 1; }".to_string();
        assert!(pairs(&[&a, &b], Mode::Exact, 120).is_empty());
    }

    #[test]
    fn renaming_matters_in_exact_mode_only() {
        // statement i chains i calls, so no window repeats inside a file once identifiers are normalised
        let chain = |tag: &str| -> String {
            (0..12)
                .map(|i| format!("let v{i} = {tag}{};\n", ".m()".repeat(i)))
                .collect()
        };
        let a = format!("fn a() {{ {} }}", chain("x"));
        let b = format!("fn a() {{ {} }}", chain("y"));
        assert!(pairs(&[&a, &b], Mode::Exact, 120).is_empty());
        let renamed = pairs(&[&a, &b], Mode::Renamed, 120);
        assert_eq!(renamed.len(), 1);
    }

    #[test]
    fn a_run_below_the_minimum_is_not_reported() {
        let a = format!("fn a() {{ {} }}", body(8, "x"));
        let b = format!("fn b() {{ {} }}", body(8, "x"));
        assert!(pairs(&[&a, &b], Mode::Exact, 120).is_empty());
    }

    #[test]
    fn test_items_comments_and_docs_are_not_tokens() {
        let src = format!(
            "/// doc\n// comment\n#[cfg(test)]\nmod t {{ fn f() {{ {} }} }}\n#[test]\nfn g() {{ {} }}\nfn keep() {{}}\n",
            body(30, "x"),
            body(30, "x")
        );
        let t = lex(&src, Mode::Exact).expect("lex");
        let text: Vec<&str> = t.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(text, ["fn", "keep", "(", ")", "{", "}"]);
    }

    #[test]
    fn cfg_not_test_is_production_code() {
        let t = lex("#[cfg(not(test))] fn f() {}", Mode::Exact).expect("lex");
        assert!(t.iter().any(|t| t.text == "f"));
    }

    #[test]
    fn a_copy_inside_one_file_is_an_inside_pair() {
        let a = format!(
            "fn a() {{ {} }}\nfn b() {{ {} }}",
            body(30, "x"),
            body(30, "x")
        );
        let got = pairs(&[&a], Mode::Exact, 120);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].file_a, got[0].file_b);
    }
}
