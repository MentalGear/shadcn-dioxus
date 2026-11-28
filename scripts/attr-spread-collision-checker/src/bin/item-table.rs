//! `item-table`: one table of every function of the workspace's Rust sources, behind
//! `scripts/check-fn-length.sh` (backlog row 542, step 1).
//!
//! It parses every `.rs` file of every workspace member with `syn`, regardless of `cfg`, follows `mod` declarations
//! to carry the `cfg` and test status of a module into its file, and writes one row per function with a body:
//!
//! `crate  file  line  end_line  length  kind  path  cfg  body_cfg  reasons`
//!
//! - `length` is the number of lines from the `fn` keyword to the closing brace.
//! - `kind` is `component` (`#[component]`, or the return type is `Element`), `hook` (named `use_*` or calls one, or
//!   calls a same-file hook), `effectful` (the signature or body names a reactive type, a runtime, browser, IO, time
//!   or shared-mutation token, belongs to or takes a struct whose fields hold reactive types, or calls a same-file
//!   effectful function), `unknown` (clean, but calls a name defined elsewhere in the crate and never pure there),
//!   `pure` (none of those) or `test` (a `#[test]` function, an item under `#[cfg(test)]`, a file under `tests/` or
//!   declared `#[cfg(test)] mod x;`). The rules are the purity census's, read from the token stream instead of text
//!   (dev-docs/research/functional-core-and-graph-ssot-2026-11-19.md, section 3).
//! - `cfg` is every `cfg` predicate the function sits under (its own, its enclosing modules', impls' and traits',
//!   and the `mod x;` declarations that lead to its file), joined by ` & `.
//! - `body_cfg` is the `cfg` predicates on statements and expressions inside the body, joined by ` | `: a wasm-only
//!   call such as `sleep.rs`'s `gloo_timers` sits here, and `reasons` names the token that made the function
//!   effectful.
//! - `reasons` is the matched effect tokens (`browser:gloo_timers;runtime-call:spawn`), `;`-joined.
//!
//! Not covered: functions defined by `macro_rules!` expansions or inside `macro_rules!` bodies; call resolution
//! beyond a bare `f(..)`, `Self::f(..)` and `self.f(..)` by name; whether a unit test reaches a function (that needs
//! call resolution through types, which the row does not describe).
//!
//! Usage: `item-table [--root <workspace dir>] [--out <file>] [--summary] [--long <n>]`
//!   --root     the workspace root holding `Cargo.toml` with `members = [..]` (default `.`)
//!   --out      write the table there instead of stdout
//!   --summary  print per-crate counts by kind and the number of non-component functions over `--long` lines
//!              (default 70) to stderr
//! A file that is not parsable Rust (a snippet spliced into generated code) is named on stderr and skipped.
//! Exit status: 0 on success, 2 on an unreadable source file or workspace.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use syn::visit::Visit;
use syn::{
    Attribute, File, ImplItemFn, Item, ItemFn, ItemImpl, ItemMod, ItemTrait, Meta, ReturnType,
    TraitItemFn, Type,
};

// ------------------------------------------------------------------------------------------------ tokens

/// The tokens of a stream as plain strings: identifiers and punctuation as written, `::` joined, every literal as written, group delimiters as their own tokens.
fn flatten(ts: TokenStream, out: &mut Vec<String>) {
    for tt in ts {
        match tt {
            TokenTree::Group(g) => {
                let (o, c) = match g.delimiter() {
                    Delimiter::Parenthesis => (Some("("), Some(")")),
                    Delimiter::Bracket => (Some("["), Some("]")),
                    Delimiter::Brace => (Some("{"), Some("}")),
                    Delimiter::None => (None, None),
                };
                if let Some(o) = o {
                    out.push(o.to_string());
                }
                flatten(g.stream(), out);
                if let Some(c) = c {
                    out.push(c.to_string());
                }
            }
            TokenTree::Ident(i) => out.push(i.to_string().trim_start_matches("r#").to_string()),
            TokenTree::Punct(p) => {
                let c = p.as_char();
                if c == ':' && out.last().is_some_and(|l| l == ":") {
                    if let Some(l) = out.last_mut() {
                        *l = "::".to_string();
                    }
                } else {
                    out.push(c.to_string());
                }
            }
            TokenTree::Literal(l) => out.push(l.to_string()),
        }
    }
}

fn tokens_of(t: &impl ToTokens) -> Vec<String> {
    let mut out = Vec::new();
    flatten(t.to_token_stream(), &mut out);
    out
}

// ------------------------------------------------------------------------------------------------ cfg

fn cfg_text(a: &Attribute) -> Option<String> {
    if !a.path().is_ident("cfg") {
        return None;
    }
    match &a.meta {
        Meta::List(l) => Some(tokens_text(&tokens_of(&l.tokens))),
        _ => None,
    }
}

fn tokens_text(toks: &[String]) -> String {
    let mut s = String::new();
    for (i, t) in toks.iter().enumerate() {
        let tight = matches!(t.as_str(), "," | ")" | "(")
            || toks.get(i.wrapping_sub(1)).is_some_and(|p| p == "(");
        if i > 0 && !tight {
            s.push(' ');
        }
        s.push_str(t);
    }
    s
}

/// `cfg(test)` or `cfg(all(test, ..))`: the item is test code.
fn is_test_cfg(text: &str) -> bool {
    let t: Vec<&str> = text
        .split([' ', ',', '(', ')'])
        .filter(|s| !s.is_empty())
        .collect();
    t.first() == Some(&"test") && t.len() == 1
        || t.first() == Some(&"all") && t.contains(&"test") && !t.contains(&"not")
}

fn cfgs_of(attrs: &[Attribute]) -> Vec<String> {
    attrs.iter().filter_map(cfg_text).collect()
}

fn is_test_attr(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path()
            .segments
            .last()
            .is_some_and(|s| s.ident == "test" || s.ident.to_string().ends_with("_test"))
    })
}

// ------------------------------------------------------------------------------------------------ records

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Component,
    Hook,
    Pure,
    Effectful,
    Unknown,
    Test,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Component => "component",
            Kind::Hook => "hook",
            Kind::Pure => "pure",
            Kind::Effectful => "effectful",
            Kind::Unknown => "unknown",
            Kind::Test => "test",
        }
    }
}

struct Rec {
    krate: String,
    file: String,
    line: usize,
    end: usize,
    name: String,
    path: String,
    impl_target: String,
    /// A method of an `impl Debug` or `impl Display`: it renders and cannot act on a signal's runtime.
    fmt_impl: bool,
    cfg: Vec<String>,
    body_cfg: BTreeSet<String>,
    has_self: bool,
    sig: Vec<String>,
    body: Vec<String>,
    kind: Kind,
    reasons: Vec<String>,
    calls: BTreeSet<String>,
}

/// What the collector knows about the file being walked.
struct FileCtx {
    krate: String,
    file: String,
    inherited_cfg: Vec<String>,
    inherited_test: bool,
}

#[derive(Default)]
struct Corpus {
    recs: Vec<Rec>,
    /// struct or enum name -> identifiers of its field types
    structs: HashMap<(String, String), BTreeSet<String>>,
    generics: HashSet<(String, String)>,
}

struct Collector<'a> {
    ctx: &'a FileCtx,
    corpus: &'a mut Corpus,
    cfg: Vec<String>,
    test: bool,
    mods: Vec<String>,
    impls: Vec<String>,
    fmt_impls: Vec<bool>,
}

fn type_target(t: &Type) -> String {
    match t {
        Type::Path(p) => p
            .path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .unwrap_or_default(),
        Type::Reference(r) => type_target(&r.elem),
        Type::Paren(p) => type_target(&p.elem),
        Type::Group(g) => type_target(&g.elem),
        _ => String::new(),
    }
}

fn returns_element(ret: &ReturnType) -> bool {
    match ret {
        ReturnType::Type(_, t) => match &**t {
            Type::Path(p) => p
                .path
                .segments
                .last()
                .is_some_and(|s| s.ident == "Element" && s.arguments.is_empty()),
            _ => false,
        },
        ReturnType::Default => false,
    }
}

/// The `cfg` predicates on statements and expressions of a body; nested items are other functions' own.
#[derive(Default)]
struct BodyCfg(BTreeSet<String>);

impl<'ast> Visit<'ast> for BodyCfg {
    fn visit_attribute(&mut self, a: &'ast Attribute) {
        if let Some(c) = cfg_text(a) {
            self.0.insert(c);
        }
    }
    fn visit_item(&mut self, _: &'ast Item) {}
}

impl Collector<'_> {
    fn add_fn(
        &mut self,
        attrs: &[Attribute],
        sig: &syn::Signature,
        block: &syn::Block,
        has_self: bool,
    ) {
        let mut cfg = self.ctx.inherited_cfg.clone();
        cfg.extend(self.cfg.iter().cloned());
        cfg.extend(cfgs_of(attrs));
        let test = self.test
            || self.ctx.inherited_test
            || is_test_attr(attrs)
            || cfg.iter().any(|c| is_test_cfg(c));
        let component = attrs.iter().any(|a| {
            a.path()
                .segments
                .last()
                .is_some_and(|s| s.ident == "component")
        }) || returns_element(&sig.output);
        let start = sig.fn_token.span.start().line;
        let end = block.brace_token.span.close().end().line;
        let mut path = self.mods.clone();
        if let Some(t) = self.impls.last().filter(|t| !t.is_empty()) {
            path.push(t.clone());
        }
        path.push(sig.ident.to_string());
        let mut body_cfg = BodyCfg::default();
        body_cfg.visit_block(block);
        let (sigt, bodyt) = if test {
            (Vec::new(), Vec::new())
        } else {
            (tokens_of(sig), tokens_of(block))
        };
        self.corpus.recs.push(Rec {
            krate: self.ctx.krate.clone(),
            file: self.ctx.file.clone(),
            line: start,
            end,
            name: sig.ident.to_string(),
            path: path.join("::"),
            impl_target: self.impls.last().cloned().unwrap_or_default(),
            fmt_impl: self.fmt_impls.last().copied().unwrap_or(false),
            cfg,
            body_cfg: body_cfg.0,
            has_self,
            sig: sigt,
            body: bodyt,
            kind: if test {
                Kind::Test
            } else if component {
                Kind::Component
            } else {
                Kind::Pure
            },
            reasons: Vec::new(),
            calls: BTreeSet::new(),
        });
    }

    fn scoped<F: FnOnce(&mut Self)>(&mut self, attrs: &[Attribute], f: F) {
        let before = self.cfg.len();
        let was_test = self.test;
        let cfgs = cfgs_of(attrs);
        if cfgs.iter().any(|c| is_test_cfg(c)) {
            self.test = true;
        }
        self.cfg.extend(cfgs);
        f(self);
        self.cfg.truncate(before);
        self.test = was_test;
    }
}

impl<'ast> Visit<'ast> for Collector<'_> {
    fn visit_item_mod(&mut self, m: &'ast ItemMod) {
        self.scoped(&m.attrs, |s| {
            s.mods.push(m.ident.to_string());
            syn::visit::visit_item_mod(s, m);
            s.mods.pop();
        });
    }
    fn visit_item_impl(&mut self, i: &'ast ItemImpl) {
        self.scoped(&i.attrs, |s| {
            s.impls.push(type_target(&i.self_ty));
            s.fmt_impls.push(
                i.trait_
                    .as_ref()
                    .and_then(|(_, p, _)| p.segments.last())
                    .is_some_and(|t| t.ident == "Debug" || t.ident == "Display"),
            );
            syn::visit::visit_item_impl(s, i);
            s.impls.pop();
            s.fmt_impls.pop();
        });
    }
    fn visit_item_trait(&mut self, t: &'ast ItemTrait) {
        self.scoped(&t.attrs, |s| {
            s.impls.push(String::new());
            s.fmt_impls.push(false);
            syn::visit::visit_item_trait(s, t);
            s.impls.pop();
            s.fmt_impls.pop();
        });
    }
    fn visit_item_fn(&mut self, f: &'ast ItemFn) {
        self.scoped(&f.attrs, |s| {
            s.add_fn(&f.attrs, &f.sig, &f.block, f.sig.receiver().is_some());
            syn::visit::visit_item_fn(s, f);
        });
    }
    fn visit_impl_item_fn(&mut self, f: &'ast ImplItemFn) {
        self.scoped(&f.attrs, |s| {
            s.add_fn(&f.attrs, &f.sig, &f.block, f.sig.receiver().is_some());
            syn::visit::visit_impl_item_fn(s, f);
        });
    }
    fn visit_trait_item_fn(&mut self, f: &'ast TraitItemFn) {
        self.scoped(&f.attrs, |s| {
            if let Some(b) = &f.default {
                s.add_fn(&f.attrs, &f.sig, b, f.sig.receiver().is_some());
            }
            syn::visit::visit_trait_item_fn(s, f);
        });
    }
    fn visit_item_struct(&mut self, s: &'ast syn::ItemStruct) {
        let mut idents = BTreeSet::new();
        for f in &s.fields {
            idents.extend(tokens_of(&f.ty));
        }
        self.corpus
            .structs
            .entry((self.ctx.krate.clone(), s.ident.to_string()))
            .or_default()
            .extend(idents);
        syn::visit::visit_item_struct(self, s);
    }
    fn visit_item_enum(&mut self, e: &'ast syn::ItemEnum) {
        let mut idents = BTreeSet::new();
        for v in &e.variants {
            for f in &v.fields {
                idents.extend(tokens_of(&f.ty));
            }
        }
        self.corpus
            .structs
            .entry((self.ctx.krate.clone(), e.ident.to_string()))
            .or_default()
            .extend(idents);
        syn::visit::visit_item_enum(self, e);
    }
    fn visit_type_param(&mut self, p: &'ast syn::TypeParam) {
        self.corpus
            .generics
            .insert((self.ctx.krate.clone(), p.ident.to_string()));
        syn::visit::visit_type_param(self, p);
    }
    fn visit_item_macro(&mut self, m: &'ast syn::ItemMacro) {
        // A `thread_local!`-style macro that holds items parses as a file; a `macro_rules!` template does not.
        if m.mac.path.is_ident("macro_rules") {
            return;
        }
        if let Ok(f) = syn::parse2::<File>(m.mac.tokens.clone()) {
            for it in &f.items {
                self.visit_item(it);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------ the rules

const REACTIVE_TYPES: &[&str] = &[
    "Signal",
    "ReadSignal",
    "ReadOnlySignal",
    "WriteSignal",
    "SyncSignal",
    "CopyValue",
    "Memo",
    "GlobalSignal",
    "GlobalMemo",
    "Store",
    "Resource",
    "Coroutine",
    "Task",
    "EventHandler",
    "Callback",
    "Event",
    "MountedData",
    "MountedEvent",
    "Runtime",
    "ScopeId",
    "ReactiveContext",
    "UseFuture",
    "Eval",
];
const SHARED_MUT: &[&str] = &[
    "RefCell",
    "Cell",
    "OnceCell",
    "thread_local",
    "AtomicBool",
    "Mutex",
    "RwLock",
];
const RUNTIME_CALLS: &[&str] = &[
    "spawn",
    "spawn_forever",
    "spawn_isomorphic",
    "schedule_update",
    "schedule_update_any",
    "needs_update",
    "consume_context",
    "try_consume_context",
    "provide_context",
    "provide_root_context",
    "current_scope_id",
    "sleep",
    "eval",
    "queue_effect",
];
const SIGNAL_METHODS: &[&str] = &[
    "set",
    "write",
    "peek",
    "with_mut",
    "write_unchecked",
    "read_unchecked",
    "read",
    "with_peek",
    "toggle",
    "call",
];
const BROWSER_PATHS: &[&str] = &[
    "document",
    "web_sys",
    "js_sys",
    "wasm_bindgen",
    "gloo_timers",
    "gloo",
    "bridge",
    "legacy",
    "transport",
    "js_listener",
    "window",
];
const IO_PATHS: &[&str] = &["fs", "env", "io", "process"];
const IO_MACROS: &[&str] = &[
    "println", "eprintln", "print", "eprint", "dbg", "warn", "info", "debug", "error", "trace",
];

fn is_atomic(t: &str) -> bool {
    t.starts_with("AtomicU") || t.starts_with("AtomicI")
}

fn at(t: &[String], i: usize) -> &str {
    t.get(i).map_or("", String::as_str)
}

/// The first token of each effect class the tokens name, as `class:token`.
fn effect_reasons(t: &[String]) -> Vec<String> {
    let mut found: BTreeMap<&'static str, String> = BTreeMap::new();
    let mut note = |class: &'static str, tok: &str| {
        found
            .entry(class)
            .or_insert_with(|| format!("{class}:{tok}"));
    };
    let peekable = t.iter().any(|x| x == "peekable" || x == "Peekable");
    for (i, tok) in t.iter().enumerate() {
        let tok = tok.as_str();
        let next = at(t, i + 1);
        let prev = if i == 0 { "" } else { at(t, i - 1) };
        if REACTIVE_TYPES.contains(&tok) && (tok != "Event" || next == "<") {
            note("reactive-type", tok);
        }
        if SHARED_MUT.contains(&tok) || is_atomic(tok) || (tok == "static" && next == "mut") {
            note("shared-mut", tok);
        }
        if tok == "borrow_mut" && prev == "." && next == "(" {
            note("shared-mut", "borrow_mut");
        }
        if RUNTIME_CALLS.contains(&tok) && next == "(" {
            note("runtime-call", tok);
        }
        if prev == "."
            && next == "("
            && SIGNAL_METHODS.contains(&tok)
            && !(tok == "peek" && peekable)
        {
            note("signal-method", tok);
        }
        if (BROWSER_PATHS.contains(&tok) && next == "::")
            || (tok == "document" && next == "(" && at(t, i + 2) == ")")
        {
            note("browser", tok);
        }
        if (matches!(
            tok,
            "Instant" | "SystemTime" | "UtcDateTime" | "OffsetDateTime"
        ) && next == "::"
            && at(t, i + 2) == "now")
            || tok == "now_local"
            || tok == "now_utc"
            || tok == "rand"
            || tok.contains("getrandom")
        {
            note("time-random", tok);
        }
        if (tok == "std" && next == "::" && IO_PATHS.contains(&at(t, i + 2))
            || tok == "std" && next == "::" && at(t, i + 2) == "net")
            || (IO_PATHS.contains(&tok) && next == "::")
            || (tok == "File" && next == "::")
            || (tok == "Command" && next == "::" && at(t, i + 2) == "new")
            || (IO_MACROS.contains(&tok) && next == "!")
            || (matches!(tok, "stdin" | "stdout" | "stderr") && next == "(")
            || (tok == "tracing" && next == "::")
        {
            note("io", tok);
        }
    }
    found.into_values().collect()
}

/// Names of the module-level `static` items of a shared-mutation type in a file's tokens.
fn shared_statics(t: &[String]) -> HashSet<String> {
    let mut out = HashSet::new();
    for (i, tok) in t.iter().enumerate() {
        if tok != "static" {
            continue;
        }
        let mut j = i + 1;
        if at(t, j) == "mut" {
            j += 1;
        }
        let name = at(t, j);
        let upper = name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase() || c == '_')
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        let ty = at(t, j + 2);
        let shared = SHARED_MUT.contains(&ty)
            || is_atomic(ty)
            || ty == "OnceCell"
            || (ty == "std" && at(t, j + 3) == "::" && matches!(at(t, j + 4), "cell" | "sync"));
        if upper && at(t, j + 1) == ":" && shared {
            out.insert(name.to_string());
        }
    }
    out
}

/// Identifiers a body calls by a bare `f(..)`, `Self::f(..)` or `self.f(..)`, with an optional turbofish.
fn bare_calls(t: &[String], own: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for i in 0..t.len() {
        let name = &t[i];
        if !name
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
        {
            continue;
        }
        let mut j = i + 1;
        if at(t, j) == "::" && at(t, j + 1) == "<" {
            let mut depth = 0usize;
            j += 1;
            while j < t.len() {
                match t[j].as_str() {
                    "<" => depth += 1,
                    ">" => {
                        depth -= 1;
                        if depth == 0 {
                            j += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
        }
        if at(t, j) != "(" {
            continue;
        }
        let prev = if i == 0 { "" } else { at(t, i - 1) };
        let prev2 = if i < 2 { "" } else { at(t, i - 2) };
        let plain = prev != "::" && prev != ".";
        let via_self = (prev == "::" && prev2 == "Self") || (prev == "." && prev2 == "self");
        if (plain || via_self) && name != own {
            out.insert(name.clone());
        }
    }
    out
}

fn calls_hook(t: &[String]) -> bool {
    let mut i = 0;
    while i < t.len() {
        if t[i].starts_with("use_") {
            let mut j = i + 1;
            if at(t, j) == "::" && at(t, j + 1) == "<" {
                while j < t.len() && t[j] != ">" {
                    j += 1;
                }
                j += 1;
            }
            if at(t, j) == "(" {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Struct and enum names of each crate whose fields name a reactive type directly. A struct that only holds another
/// such struct (a chart config whose series icon is a `Callback`) is not counted: reading its plain fields is pure.
fn reactive_structs(c: &Corpus) -> HashSet<(String, String)> {
    let mut react: HashSet<(String, String)> = c
        .structs
        .iter()
        .filter(|(_, f)| f.iter().any(|t| REACTIVE_TYPES.contains(&t.as_str())))
        .map(|(n, _)| n.clone())
        .collect();
    react.retain(|n| !c.generics.contains(n));
    react
}

/// The names a signature binds as parameters (`name:`): a call through one is not a call of a crate function.
fn bound_names(sig: &[String]) -> HashSet<String> {
    sig.iter()
        .enumerate()
        .filter(|(i, _)| at(sig, i + 1) == ":")
        .map(|(_, t)| t.clone())
        .collect()
}

fn classify(corpus: &mut Corpus, statics: &HashMap<String, HashSet<String>>) {
    let react = reactive_structs(corpus);
    let is_react = |krate: &str, name: &str| react.contains(&(krate.to_string(), name.to_string()));
    for r in corpus.recs.iter_mut().filter(|r| r.kind == Kind::Pure) {
        if r.name.starts_with("use_") || calls_hook(&r.body) {
            r.kind = Kind::Hook;
            r.reasons.push("hook".to_string());
            continue;
        }
        let mut all = r.sig.clone();
        all.extend(r.body.iter().cloned());
        r.reasons = effect_reasons(&all);
        if let Some(ss) = statics.get(&r.file) {
            if let Some(s) = ss.iter().find(|s| r.body.contains(s)) {
                r.reasons.push(format!("shared-static:{s}"));
            }
        }
        if r.has_self && !r.fmt_impl && is_react(&r.krate, &r.impl_target) {
            r.reasons.push(format!("reactive-self:{}", r.impl_target));
        }
        for (i, tok) in r.sig.iter().enumerate() {
            if is_react(&r.krate, tok) && at(&r.sig, i + 1) != "=" {
                r.reasons.push(format!("reactive-param:{tok}"));
                break;
            }
        }
        if r.reasons.is_empty() {
            let bound = bound_names(&r.sig);
            r.calls = bare_calls(&r.body, &r.name)
                .into_iter()
                .filter(|c| !bound.contains(c))
                .collect();
        } else {
            r.kind = Kind::Effectful;
        }
    }
    // A pure function that calls a same-file hook, effectful function or component is that class itself.
    loop {
        let mut classes: HashMap<(String, String), BTreeSet<&'static str>> = HashMap::new();
        for r in &corpus.recs {
            classes
                .entry((r.file.clone(), r.name.clone()))
                .or_default()
                .insert(r.kind.name());
        }
        let mut changed = false;
        for r in corpus.recs.iter_mut().filter(|r| r.kind == Kind::Pure) {
            for c in &r.calls {
                let Some(k) = classes.get(&(r.file.clone(), c.clone())) else {
                    continue;
                };
                if k.contains("hook") {
                    r.kind = Kind::Hook;
                    r.reasons.push(format!("calls-hook:{c}"));
                    changed = true;
                    break;
                }
                if k.contains("effectful") || k.contains("component") {
                    r.kind = Kind::Effectful;
                    r.reasons.push(format!("calls:{c}"));
                    changed = true;
                    break;
                }
            }
        }
        if !changed {
            break;
        }
    }
    // A pure function that calls a name defined elsewhere in its crate and never pure there is unknown.
    let mut crate_kinds: HashMap<(String, String), BTreeSet<&'static str>> = HashMap::new();
    let mut file_names: HashMap<String, HashSet<String>> = HashMap::new();
    for r in &corpus.recs {
        crate_kinds
            .entry((r.krate.clone(), r.name.clone()))
            .or_default()
            .insert(r.kind.name());
        file_names
            .entry(r.file.clone())
            .or_default()
            .insert(r.name.clone());
    }
    for r in corpus.recs.iter_mut().filter(|r| r.kind == Kind::Pure) {
        let local = &file_names[&r.file];
        for c in &r.calls {
            if local.contains(c) {
                continue;
            }
            if let Some(k) = crate_kinds.get(&(r.krate.clone(), c.clone())) {
                if !k.contains("pure") {
                    r.kind = Kind::Unknown;
                    r.reasons.push(format!(
                        "xfile:{c}={}",
                        k.iter().copied().collect::<Vec<_>>().join("/")
                    ));
                    break;
                }
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------ workspace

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
    entries.sort_by_key(|e| e.file_name());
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

/// A file whose own name or directory makes it test code: under `tests/`, `tests.rs`, `*_tests.rs`, `test_support.rs`.
fn is_test_path(rel_in_crate: &str) -> bool {
    let parts: Vec<&str> = rel_in_crate.split('/').collect();
    let file = parts.last().copied().unwrap_or("");
    parts.contains(&"tests")
        || file == "tests.rs"
        || file.ends_with("_tests.rs")
        || file == "test_support.rs"
}

/// Where a file's `mod x;` children live: next to a crate root or `mod.rs`, else in a directory named after the file.
fn module_dir(p: &Path) -> PathBuf {
    let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let parent_name = dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if matches!(stem.as_str(), "mod" | "lib" | "main" | "build")
        || matches!(parent_name.as_str(), "bin" | "examples" | "benches")
    {
        dir
    } else {
        dir.join(stem)
    }
}

/// Out-of-line `mod x;` declarations of a file: (file the module lives in, cfg predicates, test status).
fn child_modules(
    file: &File,
    base: &Path,
    inherited: &(Vec<String>, bool),
    known: &HashSet<PathBuf>,
) -> Vec<(PathBuf, (Vec<String>, bool))> {
    fn walk(
        items: &[Item],
        base: &Path,
        inh: &(Vec<String>, bool),
        known: &HashSet<PathBuf>,
        out: &mut Vec<(PathBuf, (Vec<String>, bool))>,
    ) {
        for it in items {
            let Item::Mod(m) = it else { continue };
            let cfgs = cfgs_of(&m.attrs);
            let mut state = inh.clone();
            state.1 |= cfgs.iter().any(|c| is_test_cfg(c));
            state.0.extend(cfgs);
            let name = m.ident.to_string();
            match &m.content {
                Some((_, inner)) => walk(inner, &base.join(&name), &state, known, out),
                None => {
                    let path_attr = m.attrs.iter().find_map(|a| match &a.meta {
                        Meta::NameValue(nv) if nv.path.is_ident("path") => match &nv.value {
                            syn::Expr::Lit(syn::ExprLit {
                                lit: syn::Lit::Str(s),
                                ..
                            }) => Some(s.value()),
                            _ => None,
                        },
                        _ => None,
                    });
                    let cands = match path_attr {
                        Some(p) => vec![base.join(p)],
                        None => vec![
                            base.join(format!("{name}.rs")),
                            base.join(&name).join("mod.rs"),
                        ],
                    };
                    if let Some(c) = cands.into_iter().find(|c| known.contains(c)) {
                        out.push((c, state));
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(&file.items, base, inherited, known, &mut out);
    out
}

struct Table {
    recs: Vec<Rec>,
}

fn build(root: &Path) -> Result<Table, String> {
    let mut parsed: Vec<(String, PathBuf, String, File)> = Vec::new(); // crate, abs path, rel path, ast
    let mut file_tokens: HashMap<String, Vec<String>> = HashMap::new();
    for member in members(root)? {
        let dir = root.join(&member);
        let mut files = Vec::new();
        rust_files(&dir, &mut files)?;
        for p in files {
            let src = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            // A member's `.rs` file that is not Rust (a sample spliced into generated code) is named and left out;
            // a real source file that does not parse fails the crate's own build.
            let ast = match syn::parse_file(&src) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!(
                        "item-table: skipped {}:{}: not parsable Rust: {e}",
                        p.display(),
                        e.span().start().line
                    );
                    continue;
                }
            };
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .to_string();
            parsed.push((member.clone(), p, rel, ast));
        }
    }
    let known: HashSet<PathBuf> = parsed.iter().map(|(_, p, _, _)| p.clone()).collect();
    // The cfg and test status each file inherits from the `mod x;` declarations that lead to it.
    let mut inherited: HashMap<PathBuf, (Vec<String>, bool)> = HashMap::new();
    let mut declared: HashSet<PathBuf> = HashSet::new();
    for (_, p, _, ast) in &parsed {
        for (c, _) in child_modules(ast, &module_dir(p), &(Vec::new(), false), &known) {
            declared.insert(c);
        }
    }
    let by_path: HashMap<&PathBuf, &File> = parsed.iter().map(|(_, p, _, a)| (p, a)).collect();
    let mut queue: Vec<PathBuf> = parsed
        .iter()
        .map(|(_, p, _, _)| p.clone())
        .filter(|p| !declared.contains(p))
        .collect();
    for p in &queue {
        inherited.insert(p.clone(), (Vec::new(), false));
    }
    while let Some(p) = queue.pop() {
        let state = inherited[&p].clone();
        for (child, st) in child_modules(by_path[&p], &module_dir(&p), &state, &known) {
            if !inherited.contains_key(&child) {
                inherited.insert(child.clone(), st);
                queue.push(child);
            }
        }
    }
    let mut corpus = Corpus::default();
    let mut statics: HashMap<String, HashSet<String>> = HashMap::new();
    for (krate, p, rel, ast) in &parsed {
        let in_crate = rel.strip_prefix(&format!("{krate}/")).unwrap_or(rel);
        let (cfg, mut test) = inherited.get(p).cloned().unwrap_or_default();
        test |= is_test_path(in_crate);
        for a in &ast.attrs {
            if let Some(c) = cfg_text(a) {
                test |= is_test_cfg(&c);
            }
        }
        let ctx = FileCtx {
            krate: krate.clone(),
            file: rel.clone(),
            inherited_cfg: cfg.into_iter().chain(cfgs_of(&ast.attrs)).collect(),
            inherited_test: test,
        };
        let mut c = Collector {
            ctx: &ctx,
            corpus: &mut corpus,
            cfg: Vec::new(),
            test: false,
            mods: Vec::new(),
            impls: Vec::new(),
            fmt_impls: Vec::new(),
        };
        c.visit_file(ast);
        if !test {
            file_tokens.insert(rel.clone(), tokens_of(ast));
        }
    }
    for (f, t) in &file_tokens {
        statics.insert(f.clone(), shared_statics(t));
    }
    classify(&mut corpus, &statics);
    Ok(Table { recs: corpus.recs })
}

fn render(t: &Table) -> String {
    let mut s =
        String::from("#crate\tfile\tline\tend_line\tlength\tkind\tpath\tcfg\tbody_cfg\treasons\n");
    for r in &t.recs {
        s.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            r.krate,
            r.file,
            r.line,
            r.end,
            r.end - r.line + 1,
            r.kind.name(),
            r.path,
            r.cfg.join(" & "),
            r.body_cfg.iter().cloned().collect::<Vec<_>>().join(" | "),
            r.reasons.join(";")
        ));
    }
    s
}

fn summary(t: &Table, long: usize) -> String {
    let mut s = String::new();
    let crates: BTreeSet<&str> = t.recs.iter().map(|r| r.krate.as_str()).collect();
    for c in crates {
        let rs: Vec<&Rec> = t
            .recs
            .iter()
            .filter(|r| r.krate == c && r.kind != Kind::Test)
            .collect();
        let n = |k: Kind| rs.iter().filter(|r| r.kind == k).count();
        let longs = rs
            .iter()
            .filter(|r| r.kind != Kind::Component && r.end - r.line + 1 > long)
            .count();
        s.push_str(&format!(
            "{c}: {} fns, pure {}, effectful {}, hook {}, component {}, unknown {} ({:.2}%), test {}; non-component over {long} lines: {longs}\n",
            rs.len(),
            n(Kind::Pure),
            n(Kind::Effectful),
            n(Kind::Hook),
            n(Kind::Component),
            n(Kind::Unknown),
            100.0 * n(Kind::Unknown) as f64 / rs.len().max(1) as f64,
            t.recs.iter().filter(|r| r.krate == c && r.kind == Kind::Test).count(),
        ));
    }
    let all: Vec<&Rec> = t.recs.iter().filter(|r| r.kind != Kind::Test).collect();
    s.push_str(&format!(
        "all: {} fns, unknown {} ({:.2}%)\n",
        all.len(),
        all.iter().filter(|r| r.kind == Kind::Unknown).count(),
        100.0 * all.iter().filter(|r| r.kind == Kind::Unknown).count() as f64
            / all.len().max(1) as f64
    ));
    s
}

fn main() -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut out: Option<PathBuf> = None;
    let mut want_summary = false;
    let mut long = 70usize;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--root" => root = args.next().map(PathBuf::from).unwrap_or(root),
            "--out" => out = args.next().map(PathBuf::from),
            "--summary" => want_summary = true,
            "--long" => long = args.next().and_then(|v| v.parse().ok()).unwrap_or(long),
            _ => {
                eprintln!("usage: item-table [--root <workspace dir>] [--out <file>] [--summary] [--long <n>]");
                return ExitCode::from(2);
            }
        }
    }
    let table = match build(&root) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("item-table: {e}");
            return ExitCode::from(2);
        }
    };
    let text = render(&table);
    match out {
        Some(p) => {
            if let Err(e) = fs::write(&p, text) {
                eprintln!("item-table: {}: {e}", p.display());
                return ExitCode::from(2);
            }
        }
        None => print!("{text}"),
    }
    if want_summary {
        eprint!("{}", summary(&table, long));
    }
    ExitCode::SUCCESS
}

// ------------------------------------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;

    fn table_of(files: &[(&str, &str)]) -> Table {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "item-table-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(
            dir.join("Cargo.toml"),
            "[workspace]\nmembers = [\n    \"k\",\n]\n",
        )
        .expect("write");
        for (name, text) in files {
            let p = dir.join("k").join(name);
            fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
            fs::write(p, text).expect("write");
        }
        let t = build(&dir).expect("build");
        fs::remove_dir_all(&dir).ok();
        t
    }

    fn kind_of(t: &Table, name: &str) -> &'static str {
        t.recs
            .iter()
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("no fn {name}"))
            .kind
            .name()
    }

    #[test]
    fn the_kinds_follow_the_census_rules() {
        let t = table_of(&[(
            "src/lib.rs",
            r#"
#[component]
fn Card() -> Element { rsx! {} }
fn view() -> Element { rsx! {} }
fn use_thing() -> u8 { 1 }
fn calls_hook() { let _ = use_thing(); }
fn add(a: u8, b: u8) -> u8 { a + b }
fn reads(s: Signal<u8>) -> u8 { s() }
fn spawns() { spawn(async {}); }
fn through() -> u8 { reads_local() }
fn reads_local() { spawn(async {}); }
#[test]
fn a_test() { assert_eq!(add(1, 2), 3); }
#[cfg(test)]
mod tests { fn helper() {} }
"#,
        )]);
        assert_eq!(kind_of(&t, "Card"), "component");
        assert_eq!(kind_of(&t, "view"), "component");
        assert_eq!(kind_of(&t, "use_thing"), "hook");
        assert_eq!(kind_of(&t, "calls_hook"), "hook");
        assert_eq!(kind_of(&t, "add"), "pure");
        assert_eq!(kind_of(&t, "reads"), "effectful");
        assert_eq!(kind_of(&t, "spawns"), "effectful");
        assert_eq!(kind_of(&t, "through"), "effectful");
        assert_eq!(kind_of(&t, "a_test"), "test");
        assert_eq!(kind_of(&t, "helper"), "test");
    }

    #[test]
    fn a_cross_file_call_to_a_name_that_is_never_pure_is_unknown() {
        let t = table_of(&[
            ("src/lib.rs", "mod a;\nfn caller() -> u8 { shared() }\n"),
            ("src/a.rs", "pub fn shared() { spawn(async {}); }\n"),
        ]);
        assert_eq!(kind_of(&t, "caller"), "unknown");
    }

    #[test]
    fn a_test_declared_module_file_is_test_code_and_a_wasm_module_keeps_its_cfg() {
        let t = table_of(&[
            (
                "src/lib.rs",
                "#[cfg(test)]\nmod t;\n#[cfg(target_family = \"wasm\")]\nmod w;\n",
            ),
            ("src/t.rs", "fn in_test_file() {}\n"),
            ("src/w.rs", "fn wasm_only() {}\n"),
        ]);
        assert_eq!(kind_of(&t, "in_test_file"), "test");
        let w = t
            .recs
            .iter()
            .find(|r| r.name == "wasm_only")
            .expect("wasm_only");
        assert_eq!(w.cfg, vec!["target_family = \"wasm\"".to_string()]);
    }

    #[test]
    fn a_wasm_only_call_in_a_body_is_listed_with_its_cfg_and_reason() {
        let t = table_of(&[(
            "src/lib.rs",
            "async fn sleep(d: u8) {\n    #[cfg(not(target_family = \"wasm\"))]\n    tokio::time::sleep(d).await;\n    #[cfg(target_family = \"wasm\")]\n    gloo_timers::future::sleep(d).await;\n}\n",
        )]);
        let r = &t.recs[0];
        assert_eq!(r.kind, Kind::Effectful);
        assert!(r.body_cfg.iter().any(|c| c.contains("target_family")));
        assert!(
            r.reasons.iter().any(|x| x == "browser:gloo_timers"),
            "{:?}",
            r.reasons
        );
    }

    #[test]
    fn length_runs_from_the_fn_keyword_to_the_closing_brace() {
        let t = table_of(&[(
            "src/lib.rs",
            "/// doc\n#[inline]\npub fn f() {\n    let a = 1;\n    let _ = a;\n}\n",
        )]);
        assert_eq!((t.recs[0].line, t.recs[0].end), (3, 6));
    }

    /// The agreement proof of row 542's first lane: the table's kinds against the hand-read functions of
    /// `fixtures/item-table-hand-verdicts.tsv` (60 sampled functions and the 17 long ones), on this repository's tree.
    /// Rows whose function the tree no longer has are skipped; most rows must resolve.
    #[test]
    fn the_table_agrees_with_the_hand_read_functions() {
        // cargo runs a unit test with the package root as the working directory
        let manifest = Path::new(".");
        let root = manifest.join("../..");
        let t = build(&root).expect("build the workspace table");
        let text = fs::read_to_string(manifest.join("fixtures/item-table-hand-verdicts.tsv"))
            .expect("fixture");
        let (mut sampled, mut sampled_ok, mut long, mut long_ok, mut missing) = (0, 0, 0, 0, 0);
        for l in text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let f: Vec<&str> = l.split('\t').collect();
            let (set, file, name, line, hand) =
                (f[0], f[1], f[2], f[3].parse::<usize>().expect("line"), f[4]);
            let got = t
                .recs
                .iter()
                .filter(|r| r.file == file && r.name == name)
                .min_by_key(|r| r.line.abs_diff(line));
            let Some(got) = got else {
                missing += 1;
                continue;
            };
            let ok = got.kind.name() == hand;
            if set == "long" {
                long += 1;
                long_ok += usize::from(ok);
                assert!(
                    ok,
                    "long fn {file}:{} {name}: table {}, hand {hand}",
                    got.line,
                    got.kind.name()
                );
            } else {
                sampled += 1;
                sampled_ok += usize::from(ok);
            }
        }
        assert!(
            sampled + long >= 55,
            "only {} of 77 fixture functions resolve ({missing} missing)",
            sampled + long
        );
        assert!(
            sampled_ok * 20 >= sampled * 19,
            "sampled: {sampled_ok} of {sampled} agree, 95% needed"
        );
        assert_eq!(long_ok, long);
    }
}
