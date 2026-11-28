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
//!   calls a hook of the crate), `effectful` (the signature or body names a reactive type, a runtime, browser, IO, time
//!   or shared-mutation token, belongs to or takes a reactive struct, or calls an effectful function or a component of
//!   the crate), `unknown` (no effect token, but a call it cannot resolve, or a callee set of mixed kinds), `pure`
//!   (every call resolves to a pure function of the crate or to an allow-listed std item, and nothing reactive is
//!   touched) or `test` (a `#[test]` function, an item under `#[cfg(test)]`, a file under `tests/` or declared
//!   `#[cfg(test)] mod x;`). The token rules are the purity census's, read from the token stream instead of text
//!   (dev-docs/research/functional-core-and-graph-ssot-2026-11-19.md, section 3).
//!
//! Purity fails closed. A function is `pure` only when every call site of its body resolves; a call that does not
//! resolve makes it `unknown`, never `pure`. The call sites are read from the syntax tree, every form: `f(..)`,
//! `Self::f(..)`, `Type::f(..)`, `crate::m::f(..)`, `m::f(..)`, `std::..::f(..)`, `x.f(..)` (a receiver of `self`,
//! `self.field` or a typed parameter or local narrows the callee to the methods of that type; any other receiver
//! takes every method of that name in the crate), a call through a closure, a parameter or a field (`unknown`), and
//! every macro (only the allow-listed `format!`, `vec!`, `assert!`, `matches!` family resolves, its arguments are
//! walked; any other macro is `unknown`). A callee set resolves when all its members are `pure` (the call is
//! fine), all `effectful` or components (the caller is `effectful`), or all hooks (the caller is a hook); a mixed
//! set is `unknown`. A name no crate function carries resolves through the allow-lists of std types, modules,
//! methods and bare functions (`STD_*` below); a name in neither is unresolved.
//!
//! A `.clone()` call follows its receiver's type: a type with a hand-written `impl Clone` takes that impl's verdict; a
//! resolved type without one (derived, std, a reactive handle: copying a handle reads nothing) is pure; an untyped
//! receiver is pure only when every hand-written `impl Clone` of the workspace is pure, else `unknown`.
//!
//! Reactive structs. A struct is reactive when any field names a reactive handle type (`Signal`, `Memo`,
//! `CopyValue`, `Store`, `Resource`, `Task`, ..), or names a reactive struct of the same crate, transitively. A
//! `Callback` or `EventHandler` field does not make a struct reactive: holding a callable is inert, calling it is
//! the effect, and the call is seen where it happens (`.call(..)` is a signal-method token, `(self.f)(..)` is a
//! call through a field and `unknown`). A method of a reactive struct, and a function whose signature names one,
//! is `effectful`.
//! - `cfg` is every `cfg` predicate the function sits under (its own, its enclosing modules', impls' and traits',
//!   and the `mod x;` declarations that lead to its file), joined by ` & `.
//! - `body_cfg` is the `cfg` predicates on statements and expressions inside the body, joined by ` | `: a wasm-only
//!   call such as `sleep.rs`'s `gloo_timers` sits here, and `reasons` names the token that made the function
//!   effectful.
//! - `reasons` is the matched effect tokens (`browser:gloo_timers;runtime-call:spawn`), `;`-joined.
//!
//! Not covered: functions defined by `macro_rules!` expansions or inside `macro_rules!` bodies; trait dispatch and
//! generic receivers (a method of unknown receiver type resolves by name over the crate); type inference (a receiver
//! whose type needs inference is `Other`); whether a unit test reaches a function (that needs call resolution
//! through types, which the row does not describe).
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
    /// A method of an `impl Debug` or `impl Display`: it renders its receiver and cannot act on a signal's runtime; a
    /// body that does names the token itself.
    fmt_impl: bool,
    cfg: Vec<String>,
    body_cfg: BTreeSet<String>,
    has_self: bool,
    sig: Vec<String>,
    body: Vec<String>,
    kind: Kind,
    reasons: Vec<String>,
    /// The innermost module the function sits in: an inline `mod`, else the file's module.
    module: String,
    sites: Vec<Site>,
}

/// The receiver of a method call, as far as the syntax says.
#[derive(Clone, Debug)]
enum Recv {
    SelfValue,
    /// `self.a.b`: the field names from `self` down
    SelfField(Vec<String>),
    /// `param.a.b`: the parameter's declared type and the field names below it
    FieldOf(BTreeSet<String>, Vec<String>),
    /// A parameter or annotated local: the identifiers of its declared type.
    Typed(BTreeSet<String>),
    /// The result of a std method (an iterator, a string), a literal or a cast: a std value.
    Std(String),
    Other,
}

/// One call site of a body.
#[derive(Clone, Debug)]
enum Site {
    /// `f(..)`
    Bare(String),
    /// `a::b::f(..)` with a leading `crate`, `self` and `super` dropped.
    Path { prefix: Vec<String>, name: String },
    /// `recv.f(..)`
    Method { recv: Recv, name: String },
    /// A call through a closure, a parameter, a field or a qualified path: the callee is not a named item.
    Dynamic(String),
    /// A macro outside the allow-list, or one whose arguments do not parse.
    Macro(String),
}

/// What the collector knows about the file being walked.
struct FileCtx {
    krate: String,
    file: String,
    inherited_cfg: Vec<String>,
    inherited_test: bool,
    module: String,
}

#[derive(Default)]
struct Corpus {
    recs: Vec<Rec>,
    /// struct or enum name -> identifiers of its field types
    structs: HashMap<(String, String), BTreeSet<String>>,
    /// (crate, struct) -> field name -> identifiers of the field's type
    fields: HashMap<(String, String), HashMap<String, BTreeSet<String>>>,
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

const INERT_TRAITS: &[&str] = &["Debug", "Display"];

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
            module: self
                .mods
                .last()
                .cloned()
                .unwrap_or_else(|| self.ctx.module.clone()),
            sites: if test {
                Vec::new()
            } else {
                collect_sites(sig, block)
            },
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
                    .is_some_and(|t| INERT_TRAITS.contains(&t.ident.to_string().as_str())),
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
        let key = (self.ctx.krate.clone(), s.ident.to_string());
        for (i, f) in s.fields.iter().enumerate() {
            let ts: BTreeSet<String> = tokens_of(&f.ty).into_iter().collect();
            let n = f
                .ident
                .as_ref()
                .map_or_else(|| i.to_string(), ToString::to_string);
            self.corpus
                .fields
                .entry(key.clone())
                .or_default()
                .insert(n, ts.clone());
            idents.extend(ts);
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
    "try_use_context",
    "try_router",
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
        if RUNTIME_CALLS.contains(&tok) && (next == "(" || (next == "::" && at(t, i + 2) == "<")) {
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

// ------------------------------------------------------------------------------------------------ call sites

/// Macros whose arguments are plain expressions and which act on nothing outside them.
const PURE_MACROS: &[&str] = &[
    "format",
    "vec",
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "matches",
    "write",
    "writeln",
    "unreachable",
    "panic",
    "todo",
    "unimplemented",
    "concat",
    "stringify",
    "line",
    "file",
    "column",
    "module_path",
    "include_str",
    "include_bytes",
    "cfg",
    "env",
    "option_env",
    "format_args",
    "bail",
    "anyhow",
    "ensure",
    "json",
];

/// The arguments of an allow-listed macro as expressions; `None` when they do not parse as such.
fn macro_exprs(name: &str, ts: &TokenStream) -> Option<Vec<syn::Expr>> {
    use syn::parse::Parser;
    use syn::punctuated::Punctuated;
    let list = |input: syn::parse::ParseStream| {
        Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated(input)
    };
    if name == "matches" {
        // `matches!(expr, pattern if guard)`: the expression, and a guard is not walked, so it is refused.
        let p = |input: syn::parse::ParseStream| {
            let e: syn::Expr = input.parse()?;
            let rest: TokenStream = input.parse()?;
            Ok((e, rest))
        };
        let (e, rest) = p.parse2(ts.clone()).ok()?;
        let has_guard = tokens_of(&rest).iter().any(|t| t == "if");
        return (!has_guard).then_some(vec![e]);
    }
    if name == "json" {
        return json_exprs(ts.clone());
    }
    if let Ok(l) = list.parse2(ts.clone()) {
        return Some(l.into_iter().collect());
    }
    if name == "vec" {
        // `vec![elem; n]`
        let p = |input: syn::parse::ParseStream| {
            let a: syn::Expr = input.parse()?;
            input.parse::<syn::Token![;]>()?;
            let b: syn::Expr = input.parse()?;
            Ok(vec![a, b])
        };
        return p.parse2(ts.clone()).ok();
    }
    None
}

/// The expressions inside a `json!` literal: its object values and array elements, nested; keys are not walked.
fn json_exprs(ts: TokenStream) -> Option<Vec<syn::Expr>> {
    let mut out = Vec::new();
    let mut part: Vec<TokenTree> = Vec::new();
    let mut parts: Vec<Vec<TokenTree>> = Vec::new();
    for tt in ts {
        match &tt {
            TokenTree::Punct(p) if p.as_char() == ',' => parts.push(std::mem::take(&mut part)),
            _ => part.push(tt),
        }
    }
    parts.push(part);
    for part in parts.into_iter().filter(|p| !p.is_empty()) {
        // `key: value` splits at the first lone `:` (not half of a `::`); anything else is the value itself
        let mut cut = None;
        for (i, tt) in part.iter().enumerate() {
            if let TokenTree::Punct(p) = tt {
                let joined_before = i > 0
                    && matches!(&part[i - 1], TokenTree::Punct(q) if q.as_char() == ':' && q.spacing() == proc_macro2::Spacing::Joint);
                if p.as_char() == ':'
                    && p.spacing() == proc_macro2::Spacing::Alone
                    && !joined_before
                {
                    cut = Some(i);
                    break;
                }
            }
        }
        let value: Vec<TokenTree> = match cut {
            Some(i) => part[i + 1..].to_vec(),
            None => part,
        };
        if let [TokenTree::Group(g)] = value.as_slice() {
            if matches!(g.delimiter(), Delimiter::Brace | Delimiter::Bracket) {
                out.extend(json_exprs(g.stream())?);
                continue;
            }
        }
        out.push(syn::parse2::<syn::Expr>(value.into_iter().collect()).ok()?);
    }
    Some(out)
}

#[derive(Default)]
struct SiteCollector {
    out: Vec<Site>,
    /// Identifiers the function binds (parameters, `let`s, closure parameters, patterns): a call through one is dynamic.
    bound: HashSet<String>,
    /// Parameters, annotated locals and locals bound to a typed expression, with what is known of their type.
    typed: HashMap<String, Recv>,
    /// Locals bound to a closure expression: a call of one runs the closure's body, whose calls this walk already has.
    closures: HashSet<String>,
}

fn path_names(p: &syn::Path) -> Vec<String> {
    p.segments.iter().map(|s| s.ident.to_string()).collect()
}

fn member_name(m: &syn::Member) -> String {
    match m {
        syn::Member::Named(n) => n.to_string(),
        syn::Member::Unnamed(i) => i.index.to_string(),
    }
}

/// Std methods whose result is itself a std value (an iterator, a string, a slice), so a method called on it is a std
/// method; the result of `get`, `first` or `unwrap` is not (it can be a crate type).
const STD_RESULT_METHODS: &[&str] = &[
    "iter",
    "iter_mut",
    "into_iter",
    "chars",
    "bytes",
    "lines",
    "char_indices",
    "split",
    "splitn",
    "rsplit",
    "split_whitespace",
    "keys",
    "values",
    "values_mut",
    "enumerate",
    "rev",
    "skip",
    "step_by",
    "chain",
    "zip",
    "filter",
    "map",
    "filter_map",
    "flat_map",
    "take_while",
    "skip_while",
    "peekable",
    "windows",
    "chunks",
    "drain",
    "trim",
    "trim_start",
    "trim_end",
    "as_str",
    "to_string",
    "to_lowercase",
    "to_uppercase",
    "to_ascii_lowercase",
    "to_ascii_uppercase",
    "as_bytes",
    "as_slice",
    "to_vec",
    "cloned",
    "copied",
    "inspect",
    "scan",
    "fuse",
    "cycle",
    "by_ref",
    "collect_string",
];

/// `Type::f(..)` with an upper-case `Type`: the type the constructor-like call most likely builds.
fn type_of_constructor(func: &syn::Expr) -> Option<BTreeSet<String>> {
    let syn::Expr::Path(p) = func else {
        return None;
    };
    let n = p.path.segments.len();
    if n < 2 {
        return None;
    }
    let ty = p.path.segments[n - 2].ident.to_string();
    upper_first(&ty).then(|| BTreeSet::from([ty]))
}

impl SiteCollector {
    fn note_typed(&mut self, pat: &syn::Pat, ty: &Type) {
        if let syn::Pat::Ident(i) = pat {
            self.typed.insert(
                i.ident.to_string(),
                Recv::Typed(tokens_of(ty).into_iter().collect()),
            );
        }
    }
    fn recv_of(&self, e: &syn::Expr) -> Recv {
        match e {
            syn::Expr::Paren(p) => self.recv_of(&p.expr),
            syn::Expr::Reference(r) => self.recv_of(&r.expr),
            syn::Expr::Path(p) if p.path.is_ident("self") => Recv::SelfValue,
            syn::Expr::Call(c) => type_of_constructor(&c.func).map_or(Recv::Other, Recv::Typed),
            syn::Expr::Struct(st) => Recv::Typed(BTreeSet::from([st
                .path
                .segments
                .last()
                .map(|s| s.ident.to_string())
                .unwrap_or_default()])),
            syn::Expr::Path(p) => p
                .path
                .get_ident()
                .and_then(|i| self.typed.get(&i.to_string()))
                .map_or(Recv::Other, Clone::clone),
            syn::Expr::Field(f) => match (&*f.base, &f.member) {
                (syn::Expr::Path(p), m) if p.path.is_ident("self") => {
                    Recv::SelfField(vec![member_name(m)])
                }
                (base, m) => match self.recv_of(base) {
                    Recv::SelfField(mut c) => {
                        c.push(member_name(m));
                        Recv::SelfField(c)
                    }
                    Recv::Typed(t) => Recv::FieldOf(t, vec![member_name(m)]),
                    Recv::FieldOf(t, mut c) => {
                        c.push(member_name(m));
                        Recv::FieldOf(t, c)
                    }
                    _ => Recv::Other,
                },
            },
            syn::Expr::MethodCall(m)
                if STD_RESULT_METHODS.contains(&m.method.to_string().as_str()) =>
            {
                Recv::Std(m.method.to_string())
            }
            syn::Expr::Lit(_)
            | syn::Expr::Cast(_)
            | syn::Expr::Array(_)
            | syn::Expr::Range(_)
            | syn::Expr::Tuple(_) => Recv::Std(String::new()),
            syn::Expr::Macro(m) if m.mac.path.is_ident("format") || m.mac.path.is_ident("vec") => {
                Recv::Std(String::new())
            }
            _ => Recv::Other,
        }
    }
}

impl<'ast> Visit<'ast> for SiteCollector {
    fn visit_item(&mut self, _: &'ast Item) {}
    fn visit_pat_ident(&mut self, p: &'ast syn::PatIdent) {
        self.bound.insert(p.ident.to_string());
        syn::visit::visit_pat_ident(self, p);
    }
    fn visit_local(&mut self, l: &'ast syn::Local) {
        // `let x = Type::new(..)` / `let x = Type { .. }`: x is a `Type`
        if let (syn::Pat::Ident(i), Some(init)) = (&l.pat, &l.init) {
            if matches!(&*init.expr, syn::Expr::Closure(_)) {
                self.closures.insert(i.ident.to_string());
            }
            let r = self.recv_of(&init.expr);
            if !matches!(r, Recv::Other) {
                self.typed.entry(i.ident.to_string()).or_insert(r);
            }
        }
        syn::visit::visit_local(self, l);
    }
    fn visit_pat_type(&mut self, p: &'ast syn::PatType) {
        self.note_typed(&p.pat, &p.ty);
        syn::visit::visit_pat_type(self, p);
    }
    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        match &*c.func {
            syn::Expr::Path(p) if p.qself.is_none() => {
                let mut names = path_names(&p.path);
                while matches!(
                    names.first().map(String::as_str),
                    Some("crate" | "self" | "super")
                ) && names.len() > 1
                {
                    names.remove(0);
                }
                let name = names.pop().unwrap_or_default();
                self.out.push(if names.is_empty() {
                    Site::Bare(name)
                } else {
                    Site::Path {
                        prefix: names,
                        name,
                    }
                });
            }
            f => self.out.push(Site::Dynamic(
                tokens_of(f)
                    .into_iter()
                    .take(4)
                    .collect::<Vec<_>>()
                    .join(""),
            )),
        }
        syn::visit::visit_expr_call(self, c);
    }
    fn visit_expr_method_call(&mut self, m: &'ast syn::ExprMethodCall) {
        self.out.push(Site::Method {
            recv: self.recv_of(&m.receiver),
            name: m.method.to_string(),
        });
        syn::visit::visit_expr_method_call(self, m);
    }
    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        let name = m
            .path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .unwrap_or_default();
        if !PURE_MACROS.contains(&name.as_str()) {
            self.out.push(Site::Macro(name));
            return;
        }
        match macro_exprs(&name, &m.tokens) {
            Some(es) => {
                for e in &es {
                    self.visit_expr(e);
                }
            }
            None => self.out.push(Site::Macro(format!("{name}:args"))),
        }
    }
}

/// Every call site of a function, a name it binds itself resolved as a dynamic call.
fn collect_sites(sig: &syn::Signature, block: &syn::Block) -> Vec<Site> {
    let mut c = SiteCollector::default();
    for a in &sig.inputs {
        if let syn::FnArg::Typed(t) = a {
            c.note_typed(&t.pat, &t.ty);
        }
    }
    c.visit_signature(sig);
    c.visit_block(block);
    let (bound, closures) = (c.bound, c.closures);
    c.out
        .into_iter()
        .filter(|s| !matches!(s, Site::Bare(n) if closures.contains(n)))
        .map(|s| match s {
            Site::Bare(n) if bound.contains(&n) => Site::Dynamic(n),
            s => s,
        })
        .collect()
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

/// Reactive types a struct may hold without being reactive: holding a callable is inert, calling it is the effect.
const CALLABLE_TYPES: &[&str] = &["Callback", "EventHandler"];

/// Struct and enum names of each crate that are reactive: a field names a reactive handle type, or a reactive struct
/// of the same crate (transitively). A `Callback` field alone does not count (see the module doc).
fn reactive_structs(c: &Corpus) -> HashSet<(String, String)> {
    let handle =
        |t: &String| REACTIVE_TYPES.contains(&t.as_str()) && !CALLABLE_TYPES.contains(&t.as_str());
    let mut react: HashSet<(String, String)> = c
        .structs
        .iter()
        .filter(|(_, f)| f.iter().any(handle))
        .map(|(n, _)| n.clone())
        .collect();
    loop {
        let more: Vec<(String, String)> = c
            .structs
            .iter()
            .filter(|(n, f)| {
                !react.contains(*n) && f.iter().any(|t| react.contains(&(n.0.clone(), t.clone())))
            })
            .map(|(n, _)| n.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        react.extend(more);
    }
    react.retain(|n| !c.generics.contains(n));
    react
}

/// Std and core types and modules whose items (`String::from`, `mem::take`, `f64::from`) act on nothing outside
/// their arguments. Items that read the clock, the environment or IO are caught earlier by their tokens.
const STD_TYPES: &[&str] = &[
    "String",
    "Vec",
    "Option",
    "Result",
    "Box",
    "Rc",
    "Arc",
    "HashMap",
    "HashSet",
    "BTreeMap",
    "BTreeSet",
    "VecDeque",
    "BinaryHeap",
    "Duration",
    "Cow",
    "PhantomData",
    "Ordering",
    "Default",
    "From",
    "Into",
    "Iterator",
    "IntoIterator",
    "FromStr",
    "ToString",
    "TryFrom",
    "TryInto",
    "Range",
    "Reverse",
    "char",
    "str",
    "bool",
    "f32",
    "f64",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "isize",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "usize",
    "mem",
    "cmp",
    "iter",
    "convert",
    "fmt",
    "array",
    "slice",
    "rc",
    "option",
    "result",
    "string",
    "vec",
    "num",
    "ops",
    "borrow",
    "hash",
    "marker",
    "any",
    "clone",
    "boxed",
    "collections",
    "default",
    "time",
    "Date",
    "Month",
    "Weekday",
    "PrimitiveDateTime",
    "UtcDateTime",
    "OffsetDateTime",
    "UtcOffset",
    // data types and modules of the serde and dioxus crates whose constructors build a value
    "serde_json",
    "serde",
    "Map",
    "Value",
    "Attribute",
    "ClientPoint",
    "PixelsSize",
    "VNode",
    "Event",
];
/// Bare functions of the std prelude and common `use std::..` imports.
const STD_BARE: &[&str] = &[
    "max",
    "min",
    "drop",
    "swap",
    "replace",
    "take",
    "identity",
    "from_fn",
    "once",
    "repeat",
    "empty",
    "zip",
    "size_of",
    "type_name",
    "successors",
    "repeat_with",
];
/// Std methods that act on nothing but the receiver and the arguments; consulted only for a method name no function
/// of the crate carries (or when the receiver's declared type holds no crate type with that method).
const STD_METHODS: &[&str] = &[
    // conversions and access
    "clone",
    "to_string",
    "to_owned",
    "into",
    "try_into",
    "from",
    "as_ref",
    "as_mut",
    "as_str",
    "as_slice",
    "as_bytes",
    "to_vec",
    "into_iter",
    "iter",
    "iter_mut",
    "len",
    "is_empty",
    "get",
    "get_mut",
    "first",
    "last",
    "contains",
    "contains_key",
    "keys",
    "values",
    "values_mut",
    "entry",
    "or_insert",
    "or_insert_with",
    "or_default",
    "and_modify",
    "insert",
    "remove",
    "push",
    "pop",
    "push_str",
    "extend",
    "clear",
    "truncate",
    "retain",
    "drain",
    "split_off",
    "append",
    "swap",
    "reverse",
    "sort",
    "sort_by",
    "sort_by_key",
    "sort_unstable",
    "sort_unstable_by",
    "sort_unstable_by_key",
    "dedup",
    "resize",
    "fill",
    "concat",
    "join",
    "split_at",
    "split_first",
    "split_last",
    "chunks",
    "windows",
    "copy_from_slice",
    "binary_search",
    "binary_search_by",
    "binary_search_by_key",
    "partition_point",
    "starts_with",
    "ends_with",
    "find_map",
    // option and result
    "unwrap",
    "expect",
    "unwrap_or",
    "unwrap_or_else",
    "unwrap_or_default",
    "ok",
    "err",
    "ok_or",
    "ok_or_else",
    "map",
    "map_err",
    "map_or",
    "map_or_else",
    "and_then",
    "or_else",
    "or",
    "and",
    "filter",
    "is_some",
    "is_none",
    "is_ok",
    "is_err",
    "is_some_and",
    "is_none_or",
    "is_ok_and",
    "cloned",
    "copied",
    "as_deref",
    "take",
    "replace",
    "zip",
    "flatten",
    "transpose",
    "unzip",
    "xor",
    "get_or_insert_with",
    "inspect",
    // iterators
    "collect",
    "next",
    "rev",
    "enumerate",
    "skip",
    "step_by",
    "take_while",
    "skip_while",
    "chain",
    "peekable",
    "fold",
    "sum",
    "product",
    "count",
    "min",
    "max",
    "min_by",
    "max_by",
    "min_by_key",
    "max_by_key",
    "any",
    "all",
    "find",
    "position",
    "rposition",
    "filter_map",
    "flat_map",
    "for_each",
    "last",
    "nth",
    "cycle",
    "scan",
    "fuse",
    "partition",
    "try_fold",
    "rfind",
    "map_while",
    "sum",
    "nth_back",
    "next_back",
    "by_ref",
    "cmp",
    "eq",
    "ne",
    "lt",
    "le",
    "gt",
    "ge",
    "partial_cmp",
    "then",
    "then_some",
    "then_with",
    "is_lt",
    "is_le",
    "is_gt",
    "is_ge",
    "is_eq",
    "is_ne",
    "reverse",
    "min_by",
    "max_by",
    "dedup_by_key",
    "rev",
    // strings and chars
    "trim",
    "trim_start",
    "trim_end",
    "trim_matches",
    "trim_start_matches",
    "trim_end_matches",
    "strip_prefix",
    "strip_suffix",
    "split",
    "splitn",
    "rsplit",
    "rsplit_once",
    "split_once",
    "split_whitespace",
    "split_terminator",
    "lines",
    "chars",
    "char_indices",
    "bytes",
    "to_lowercase",
    "to_uppercase",
    "to_ascii_lowercase",
    "to_ascii_uppercase",
    "eq_ignore_ascii_case",
    "repeat",
    "replacen",
    "parse",
    "find",
    "rfind",
    "matches",
    "is_char_boundary",
    "is_alphabetic",
    "is_alphanumeric",
    "is_numeric",
    "is_whitespace",
    "is_ascii",
    "is_ascii_digit",
    "is_ascii_alphabetic",
    "is_ascii_alphanumeric",
    "is_ascii_uppercase",
    "is_ascii_lowercase",
    "is_ascii_punctuation",
    "is_ascii_whitespace",
    "is_uppercase",
    "is_lowercase",
    "is_control",
    "is_digit",
    "to_digit",
    "len_utf8",
    "from_digit",
    "escape_default",
    "write_str",
    "write_fmt",
    "into_boxed_str",
    "into_bytes",
    "from_utf8",
    "from_utf8_lossy",
    "format",
    "push_back",
    "push_front",
    "pop_back",
    "pop_front",
    "front",
    "back",
    "front_mut",
    "back_mut",
    // numbers
    "abs",
    "pow",
    "powi",
    "powf",
    "sqrt",
    "cbrt",
    "floor",
    "ceil",
    "round",
    "trunc",
    "fract",
    "signum",
    "clamp",
    "rem_euclid",
    "div_euclid",
    "saturating_sub",
    "saturating_add",
    "saturating_mul",
    "wrapping_add",
    "wrapping_sub",
    "wrapping_mul",
    "checked_add",
    "checked_sub",
    "checked_mul",
    "checked_div",
    "checked_rem",
    "overflowing_add",
    "abs_diff",
    "is_nan",
    "is_finite",
    "is_infinite",
    "is_sign_negative",
    "is_sign_positive",
    "to_bits",
    "from_bits",
    "min_value",
    "max_value",
    "leading_zeros",
    "trailing_zeros",
    "count_ones",
    "next_power_of_two",
    "is_power_of_two",
    "exp",
    "ln",
    "log10",
    "log2",
    "sin",
    "cos",
    "tan",
    "atan2",
    "atan",
    "asin",
    "acos",
    "hypot",
    "to_degrees",
    "to_radians",
    "mul_add",
    "total_cmp",
    "isqrt",
    "ilog2",
    "ilog10",
    "as_millis",
    "as_secs",
    "as_secs_f64",
    "as_secs_f32",
    "as_micros",
    "as_nanos",
    "from_millis",
    "from_secs",
    "from_secs_f64",
    "subsec_millis",
    "div_ceil",
    "midpoint",
    "exp2",
    "round_ties_even",
    "copysign",
    // misc
    "hash",
    "fmt",
    "default",
    "to_le_bytes",
    "to_be_bytes",
    "from_le_bytes",
    "type_id",
    "unwrap_unchecked",
    "bitand",
    "bitor",
    "not",
    "add",
    "sub",
    "mul",
    "div",
    "neg",
    "rem",
    "deref",
    "deref_mut",
    "borrow_ref",
    "as_ptr",
    "get_or_insert",
    "first_mut",
    "last_mut",
    "iter_chunks",
    "chunks_exact",
    "rchunks",
    "rotate_left",
    "rotate_right",
    "swap_remove",
    "extend_from_slice",
    "insert_str",
    "remove_entry",
    "range",
    "split_at_mut",
    "split_inclusive",
    "unsigned_abs",
    "wrapping_neg",
    "saturating_add_signed",
    "is_multiple_of",
    "to_path_buf",
    "to_str",
    "to_string_lossy",
    "parent",
    "file_name",
    "extension",
    "downcast_ref",
    "finish",
    "year",
    "month",
    "day",
    "weekday",
    "ordinal",
    "replace_day",
    "replace_month",
    "replace_year",
    "number_days_from_monday",
    "number_from_monday",
    "from_calendar_date",
    "hour",
    "minute",
    "second",
    "saturating_duration_since",
    "unraw",
    "length",
    "next_day",
    "previous_day",
    "into_color",
    "serialize_str",
    "with_context",
    "context",
    "nth_next",
    "nth_prev",
    "previous",
    "to_ascii",
    "into_inner",
    "into_boxed_slice",
    "leak",
    "unwrap_err",
    "expect_err",
    "map_or_default",
    "sum_by",
    "is_sorted",
    "iter_rev",
    "retain_mut",
    "extract_if",
    "with_capacity",
    "reserve",
    "shrink_to_fit",
    "capacity",
    "new",
    "from_iter",
    "into_keys",
    "into_values",
    "first_key_value",
    "last_key_value",
    "pop_first",
    "pop_last",
    "append_to",
    "fold_while",
    "rev_iter",
    "ends_with_str",
    "last_mut_ref",
    "try_from",
    "try_into_inner",
];

/// What a call site resolves to.
enum Res {
    /// A std or constructor call that is pure.
    Ok,
    /// The crate functions the call may reach, with the call's name for the reason.
    Cands(Vec<usize>, String, bool),
    /// Nothing to resolve it to.
    Unresolved(String),
}

struct Index {
    /// (crate, name) -> every non-test function of that name
    by_name: HashMap<(String, String), Vec<usize>>,
    /// name -> every non-test function of that name in the workspace
    any_crate: HashMap<String, Vec<usize>>,
    /// (crate, module names) of every function: a module a `m::f` call can name
    modules: HashSet<(String, String)>,
}

fn upper_first(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_uppercase)
}

/// The declared type's identifiers of the field reached by `chain` from a value of one of `types`; `None` when a link
/// is not a named field of a struct of the crate.
fn field_chain(
    corpus: &Corpus,
    krate: &str,
    types: &BTreeSet<String>,
    chain: &[String],
) -> Option<BTreeSet<String>> {
    let mut cur = types.clone();
    for f in chain {
        let next = cur.iter().find_map(|t| {
            corpus
                .fields
                .get(&(krate.to_string(), t.clone()))
                .and_then(|m| m.get(f))
        })?;
        cur = next.clone();
    }
    Some(cur)
}

fn resolve(corpus: &Corpus, ix: &Index, r: &Rec, site: &Site) -> Res {
    // The crate's own functions of that name; none: those of the other workspace crates (a dependency's item).
    let named_in = |name: &str, keep: &dyn Fn(&Rec) -> bool, cross: bool| -> Vec<usize> {
        let pick = |v: Option<&Vec<usize>>| -> Vec<usize> {
            v.map(|v| {
                v.iter()
                    .copied()
                    .filter(|&i| keep(&corpus.recs[i]))
                    .collect()
            })
            .unwrap_or_default()
        };
        let own = pick(ix.by_name.get(&(r.krate.clone(), name.to_string())));
        if own.is_empty() && cross {
            pick(ix.any_crate.get(name))
        } else {
            own
        }
    };
    let named = |name: &str, keep: &dyn Fn(&Rec) -> bool| named_in(name, keep, true);
    // A std method name on a receiver of a type outside the crate is the std method, not a same-named one of another
    // crate.
    let named_method = |name: &str| named_in(name, &|c| c.has_self, !STD_METHODS.contains(&name));
    let std_method = |n: &str| STD_METHODS.contains(&n);
    match site {
        Site::Dynamic(d) => Res::Unresolved(format!("dynamic:{d}")),
        Site::Macro(m) => Res::Unresolved(format!("macro:{m}")),
        Site::Bare(name) => {
            let free = named(name, &|c| !c.has_self && c.impl_target.is_empty());
            let same: Vec<usize> = free
                .iter()
                .copied()
                .filter(|&i| corpus.recs[i].file == r.file)
                .collect();
            if !same.is_empty() {
                Res::Cands(same, name.clone(), false)
            } else if !free.is_empty() {
                Res::Cands(free, name.clone(), false)
            } else if upper_first(name) || STD_BARE.contains(&name.as_str()) {
                Res::Ok
            } else {
                Res::Unresolved(format!("fn:{name}"))
            }
        }
        Site::Method { recv, name } => {
            let own = named_method(name);
            let typed: Option<BTreeSet<String>> = match recv {
                Recv::SelfValue => Some(BTreeSet::from([r.impl_target.clone()])),
                Recv::SelfField(c) => field_chain(
                    corpus,
                    &r.krate,
                    &BTreeSet::from([r.impl_target.clone()]),
                    c,
                ),
                Recv::FieldOf(t, c) => field_chain(corpus, &r.krate, t, c),
                Recv::Typed(t) => Some(t.clone()),
                Recv::Std(via) => {
                    if std_method(name) && (via.is_empty() || named_method(via).is_empty()) {
                        return Res::Ok;
                    }
                    None
                }
                Recv::Other => None,
            };
            if let Some(types) = typed {
                let narrowed: Vec<usize> = own
                    .iter()
                    .copied()
                    .filter(|&i| types.contains(&corpus.recs[i].impl_target))
                    .collect();
                if !narrowed.is_empty() {
                    return Res::Cands(narrowed, name.clone(), false);
                }
                if std_method(name) {
                    return Res::Ok;
                }
            }
            if name == "clone" {
                // an untyped `.clone()` is pure only when every hand-written `impl Clone` of the workspace is
                let all: Vec<usize> = ix
                    .any_crate
                    .get("clone")
                    .map(|v| {
                        v.iter()
                            .copied()
                            .filter(|&i| corpus.recs[i].has_self)
                            .collect()
                    })
                    .unwrap_or_default();
                return if all.is_empty() {
                    Res::Ok
                } else {
                    Res::Cands(all, name.clone(), true)
                };
            }
            if !own.is_empty() {
                // the receiver's type is not known: a std method of that name is as possible as the crate's
                Res::Cands(own, name.clone(), std_method(name))
            } else if std_method(name) {
                Res::Ok
            } else {
                Res::Unresolved(format!("method:{name}"))
            }
        }
        Site::Path { prefix, name } => {
            let first = prefix.first().map_or("", String::as_str);
            let last = prefix.last().map_or("", String::as_str);
            if matches!(first, "std" | "core" | "alloc") {
                let m = prefix.get(1).map_or("", String::as_str);
                return if prefix.len() == 1 || STD_TYPES.contains(&m) {
                    Res::Ok
                } else {
                    Res::Unresolved(format!("path:{}::{name}", prefix.join("::")))
                };
            }
            let label = format!("{}::{name}", prefix.join("::"));
            if upper_first(last) {
                let ty = if last == "Self" {
                    r.impl_target.as_str()
                } else {
                    last
                };
                let c = named(name, &|c| c.impl_target == ty);
                if !c.is_empty() {
                    Res::Cands(c, label, false)
                } else if upper_first(name)
                    || STD_TYPES.contains(&last)
                    || (std_method(name)
                        && corpus
                            .structs
                            .contains_key(&(r.krate.clone(), ty.to_string())))
                {
                    Res::Ok
                } else {
                    Res::Unresolved(format!("path:{label}"))
                }
            } else {
                let free = named(name, &|c| !c.has_self && c.impl_target.is_empty());
                let in_module: Vec<usize> = free
                    .iter()
                    .copied()
                    .filter(|&i| corpus.recs[i].module == last)
                    .collect();
                if !in_module.is_empty() {
                    Res::Cands(in_module, label, false)
                } else if STD_TYPES.contains(&last) {
                    Res::Ok
                } else if !free.is_empty()
                    && ix.modules.contains(&(r.krate.clone(), last.to_string()))
                {
                    // a re-export: the module names the function through a `pub use`
                    Res::Cands(free, label, false)
                } else {
                    Res::Unresolved(format!("path:{label}"))
                }
            }
        }
    }
}

/// The kind a function takes from the callee sets of its call sites: a hook callee first, then an effectful one, then
/// an unresolved or mixed one; `None` when every site is pure.
fn site_verdict(res: &[Res], kinds: &[Kind], paths: &[String]) -> Option<(Kind, String)> {
    let (mut hook, mut eff, mut unk) = (None, None, None);
    for r in res {
        match r {
            Res::Ok => {}
            Res::Unresolved(why) => {
                unk.get_or_insert(format!("unresolved:{why}"));
            }
            Res::Cands(c, label, ambiguous) => {
                let ks: Vec<Kind> = c.iter().map(|&i| kinds[i]).collect();
                if ks.iter().all(|&k| k == Kind::Pure) {
                    continue;
                }
                let all = |f: fn(Kind) -> bool| ks.iter().all(|&k| f(k));
                if !*ambiguous && all(|k| k == Kind::Hook) {
                    hook.get_or_insert(format!("calls-hook:{label}"));
                } else if !*ambiguous && all(|k| matches!(k, Kind::Effectful | Kind::Component)) {
                    eff.get_or_insert(format!("calls:{label}"));
                } else {
                    let kinds_of: Vec<String> = c
                        .iter()
                        .take(4)
                        .map(|&i| format!("{}={}", paths[i], kinds[i].name()))
                        .collect();
                    unk.get_or_insert(format!("unresolved:mixed:{label}[{}]", kinds_of.join(",")));
                }
            }
        }
    }
    hook.map(|w| (Kind::Hook, w))
        .or_else(|| eff.map(|w| (Kind::Effectful, w)))
        .or_else(|| unk.map(|w| (Kind::Unknown, w)))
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
        if !r.reasons.is_empty() {
            r.kind = Kind::Effectful;
        }
    }
    let mut ix = Index {
        by_name: HashMap::new(),
        any_crate: HashMap::new(),
        modules: HashSet::new(),
    };
    for (i, r) in corpus
        .recs
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind != Kind::Test)
    {
        ix.by_name
            .entry((r.krate.clone(), r.name.clone()))
            .or_default()
            .push(i);
        ix.any_crate.entry(r.name.clone()).or_default().push(i);
        ix.modules.insert((r.krate.clone(), r.module.clone()));
    }
    let resolved: Vec<Vec<Res>> = corpus
        .recs
        .iter()
        .map(|r| {
            if r.kind == Kind::Pure {
                r.sites.iter().map(|s| resolve(corpus, &ix, r, s)).collect()
            } else {
                Vec::new()
            }
        })
        .collect();
    let paths: Vec<String> = corpus.recs.iter().map(|r| r.path.clone()).collect();
    // A pure function takes the class of its callees; a cycle of pure functions stays pure.
    loop {
        let kinds: Vec<Kind> = corpus.recs.iter().map(|r| r.kind).collect();
        let mut changed = false;
        for (i, r) in corpus
            .recs
            .iter_mut()
            .enumerate()
            .filter(|(_, r)| r.kind == Kind::Pure)
        {
            if let Some((k, why)) = site_verdict(&resolved[i], &kinds, &paths) {
                r.kind = k;
                r.reasons.push(why);
                changed = true;
            }
        }
        if !changed {
            break;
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

/// The module a file defines, by its last component: `a/b.rs` and `a/b/mod.rs` are `b`, a crate root is `crate`.
fn module_of(rel_in_crate: &str) -> String {
    let p = Path::new(rel_in_crate);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if matches!(stem.as_str(), "lib" | "main") {
        return "crate".to_string();
    }
    if stem == "mod" {
        return p
            .parent()
            .and_then(Path::file_name)
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
    }
    stem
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
            module: module_of(in_crate),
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
    fn a_cross_file_call_to_an_effectful_fn_is_effectful() {
        let t = table_of(&[
            ("src/lib.rs", "mod a;\nfn caller() -> u8 { shared() }\n"),
            ("src/a.rs", "pub fn shared() { spawn(async {}); }\n"),
        ]);
        assert_eq!(kind_of(&t, "caller"), "effectful");
    }

    // The three functions an independent verification found classified pure while they act on the runtime.

    #[test]
    fn a_path_qualified_call_to_a_context_fn_is_not_pure() {
        // `toast.rs`'s `ensure_toast_base_styles` calls `crate::window_once::first_in_window::<T>()`
        let t = table_of(&[
            (
                "src/lib.rs",
                "mod window_once;\nfn ensure() { crate::window_once::first_in_window::<u8>(); }\n",
            ),
            (
                "src/window_once.rs",
                "pub fn first_in_window<T>() -> bool { consume_context::<T>(); true }\n",
            ),
        ]);
        assert_eq!(kind_of(&t, "ensure"), "effectful");
    }

    #[test]
    fn a_method_on_a_field_that_holds_a_signal_is_not_pure() {
        // `CloseDwell::is_pending` runs `self.task.is_pending_untracked()` on a `DelayedAction` that holds a signal
        let t = table_of(&[(
            "src/lib.rs",
            "struct Delayed { s: Signal<u8> }\nimpl Delayed { fn pending_untracked(&self) -> bool { self.s.peek() > 0 } }\nstruct Dwell { task: Delayed }\nimpl Dwell { fn is_pending(&self) -> bool { self.task.pending_untracked() } fn label(&self) -> u8 { 1 } }\n",
        )]);
        assert_eq!(kind_of(&t, "is_pending"), "effectful");
        assert_eq!(
            kind_of(&t, "label"),
            "effectful",
            "a method of a reactive struct"
        );
    }

    #[test]
    fn a_method_on_a_nested_reactive_struct_is_not_pure() {
        // `MessageScrollerApi::scroll_to_start` runs `self.ctx.send(..)`; the context holds the signals
        let t = table_of(&[(
            "src/lib.rs",
            "struct Ctx { s: Signal<u8> }\nimpl Ctx { fn send(&self, v: u8) { self.s.set(v) } }\nstruct Api { ctx: Ctx }\nimpl Api { fn scroll_to_start(&self) { self.ctx.send(1) } }\n",
        )]);
        assert_eq!(kind_of(&t, "scroll_to_start"), "effectful");
    }

    #[test]
    fn a_call_that_does_not_resolve_is_unknown_never_pure() {
        let t = table_of(&[(
            "src/lib.rs",
            "fn through_closure(f: fn(u8) -> u8) -> u8 { f(1) }\nfn unknown_method(x: Foreign) -> u8 { x.frobnicate() }\nfn unknown_path() -> u8 { other::thing() }\nfn unknown_macro() -> u8 { mystery!(1) }\nfn through_field(s: S) -> u8 { (s.f)(1) }\nstruct S { f: fn(u8) -> u8 }\n",
        )]);
        for n in [
            "through_closure",
            "unknown_method",
            "unknown_path",
            "unknown_macro",
            "through_field",
        ] {
            assert_eq!(kind_of(&t, n), "unknown", "{n}");
        }
    }

    #[test]
    fn clone_follows_its_receivers_type_and_an_untyped_one_the_workspace() {
        let t = table_of(&[(
            "src/lib.rs",
            "struct E { n: u8 }\nimpl Clone for E { fn clone(&self) -> Self { spawn(async {}); E { n: self.n } } }\n#[derive(Clone)]\nstruct D { n: u8 }\nfn typed_derived(d: &D) -> D { d.clone() }\nfn typed_effectful(e: &E) -> E { e.clone() }\nfn untyped(xs: Vec<E>) -> usize { xs.iter().map(|e| e.clone()).count() }\n",
        )]);
        assert_eq!(kind_of(&t, "typed_derived"), "pure");
        assert_eq!(kind_of(&t, "typed_effectful"), "effectful");
        assert_eq!(kind_of(&t, "untyped"), "unknown");
        let safe = table_of(&[(
            "src/lib.rs",
            "struct P { n: u8 }\nimpl Clone for P { fn clone(&self) -> Self { P { n: self.n } } }\nfn untyped(xs: Vec<P>) -> usize { xs.iter().map(|e| e.clone()).count() }\n",
        )]);
        assert_eq!(kind_of(&safe, "untyped"), "pure");
    }

    #[test]
    fn std_calls_and_a_struct_that_only_holds_a_callback_stay_pure() {
        let t = table_of(&[(
            "src/lib.rs",
            "struct Config { icon: Callback<u8>, n: u8 }\nfn width(c: &Config) -> usize { let v: Vec<u8> = vec![c.n; 3]; format!(\"{}\", v.len()).len() + std::cmp::max(1, 2) + String::from(\"a\").len() }\nimpl Config { fn n(&self) -> u8 { self.n } }\n",
        )]);
        assert_eq!(kind_of(&t, "width"), "pure");
        assert_eq!(kind_of(&t, "n"), "pure");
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
    /// Purity fails closed, so the table may say `unknown` where the hand read says `pure`, never the reverse: no
    /// function the hand read calls effectful, hook or unknown is `pure`, and no other disagreement exists. Rows whose
    /// function the tree no longer has are skipped; most rows must resolve.
    #[test]
    fn the_table_never_overstates_the_hand_read_functions() {
        // cargo runs a unit test with the package root as the working directory
        let manifest = Path::new(".");
        let root = manifest.join("../..");
        let t = build(&root).expect("build the workspace table");
        let text = fs::read_to_string(manifest.join("fixtures/item-table-hand-verdicts.tsv"))
            .expect("fixture");
        let (mut resolved, mut agree, mut missing) = (0, 0, 0);
        for l in text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let f: Vec<&str> = l.split('\t').collect();
            let (file, name, line, hand) = (f[1], f[2], f[3].parse::<usize>().expect("line"), f[4]);
            let got = t
                .recs
                .iter()
                .filter(|r| r.file == file && r.name == name)
                .min_by_key(|r| r.line.abs_diff(line));
            let Some(got) = got else {
                missing += 1;
                continue;
            };
            resolved += 1;
            let kind = got.kind.name();
            agree += usize::from(kind == hand);
            assert!(
                kind == hand || kind == "unknown",
                "{file}:{} {name}: table {kind}, hand {hand} (a disagreement must be `unknown`, never a verdict)",
                got.line
            );
        }
        assert!(
            resolved >= 55,
            "only {resolved} of 77 fixture functions resolve ({missing} missing)"
        );
        assert!(
            agree * 4 >= resolved * 3,
            "{agree} of {resolved} agree, 75% needed"
        );
    }
}
