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
//! `Self::f(..)`, `Type::f(..)`, `crate::m::f(..)`, `m::f(..)`, `std::..::f(..)`, `x.f(..)` (see receiver typing
//! below; a receiver whose type is not known takes every method of that name in the crate), a call through a
//! closure, a parameter or a field (`unknown`), and every macro (only the allow-listed `format!`, `vec!`, `assert!`,
//! `matches!`, `attributes!` family resolves, its arguments are walked; any other macro is `unknown`). A callee set
//! resolves when all its members are `pure` (the call is fine), all `effectful` or components (the caller is
//! `effectful`), or all hooks (the caller is a hook); a mixed set is `unknown`. A name no crate function carries
//! resolves through the allow-lists of std types, modules, methods and bare functions (`STD_*` below) and of
//! external value types (`EXTERNAL_*`, each entry with its reason); a name in none is unresolved.
//!
//! Receiver typing is syntactic, from declarations only, and fails closed. A receiver has a type when it is `self`,
//! a field chain from `self` or from a typed value (the struct's declared field types), a parameter or a `let x: T`
//! (the declared type), a binding of a call (`let x = f(..)`, `Type::f(..)`, `a.f(..)`: the callee's declared return
//! type, `Self` read as the impl's type; an `impl Iterator` return is a std iterator), a struct literal, a tuple
//! member, an element of a `Vec`, slice or array, a `const` or `static` (its declared type), the value inside an
//! `Option` or `Result` (`?`, `unwrap`, `Some(x)`, `Ok(x)` patterns of a typed scrutinee), the item of a `for` loop
//! or of an iterator closure over a typed collection, or the result of a comparison. The head of the type decides: a
//! std collection or `Option` keeps its own std methods and only `Box`, `Rc`, `Arc`, `Cow`, `Ref` and `RefMut` pass
//! the method lookup on to their argument. A generic parameter, an alias, an associated type, a `dyn`, an `impl`
//! other than a std iterator, a type that implements `Deref` and a name bound twice in one scope (the later binding
//! wins from its `let` to the end of its block, arm or closure) have no type. A default method of a trait reaches
//! the types that implement the trait, and a blanket impl reaches every type. A call through `syn::visit::visit_*`
//! or the default `Visit` methods is as pure as every `impl Visit` method of the crate.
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
//! generic receivers (a method of unknown receiver type resolves by name over the crate); type inference beyond the
//! declarations above (the result type of a closure, an operator, a generic call, a `match` or `if` value is
//! unknown); whether a unit test reaches a function (that needs call resolution through types, which the row does
//! not describe).
//!
//! `ITEM_TABLE_WHY=<path substring>` prints, to stderr, how each call site of the matching functions resolved.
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
    /// The trait a default method is declared in; empty for any other function.
    trait_decl: String,
    /// The trait an `impl Trait for Type` method belongs to; empty for any other function.
    of_trait: String,
    /// A method of an `impl Debug`, `impl Display` or `impl Clone`: it renders or copies its receiver and cannot act
    /// on a signal's runtime; a body that does names the token itself.
    fmt_impl: bool,
    cfg: Vec<String>,
    body_cfg: BTreeSet<String>,
    has_self: bool,
    sig: Vec<String>,
    /// The tokens of the declared return type.
    ret: Vec<String>,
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
    FieldOf(Vec<String>, Vec<String>),
    /// A parameter or annotated local: the tokens of its declared type.
    Typed(Vec<String>),
    /// The result of a std method (an iterator, a string), a literal or a cast: a std value.
    Std(String),
    /// A `const` or `static` of the crate by name: its declared type.
    Const(String),
    /// The value a call returns: its declared return type, read where the call resolves.
    Ret(Box<Site>),
    /// `x?`, `x.unwrap()`, `x.expect(..)`: the value inside the receiver's `Option` or `Result`.
    Peel(Box<Recv>),
    /// A field of a value whose type is read where the call resolves.
    Field(Box<Recv>, String),
    /// `x[i]`, `x[a..b]`: an element of the receiver's `Vec`, slice or array, or (a range) a slice of it.
    Index(Box<Recv>, bool),
    /// The `n`th member of the tuple the receiver's declared type is.
    Elem(Box<Recv>, usize),
    /// An item of the receiver as an iterator or a collection: what `for x in recv` and an iterator closure bind.
    Item(Box<Recv>),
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
    /// The destination of a `write!` or `writeln!`.
    Write(Recv),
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
    /// (crate, name) -> identifiers of the declared type of a `const` or `static`
    consts: HashMap<(String, String), Vec<String>>,
    /// (crate, struct) -> field name -> tokens of the field's declared type
    field_toks: HashMap<(String, String), HashMap<String, Vec<String>>>,
    /// (crate, type, trait) of every `impl Trait for Type`
    implements: HashSet<(String, String, String)>,
}

struct Collector<'a> {
    ctx: &'a FileCtx,
    corpus: &'a mut Corpus,
    cfg: Vec<String>,
    test: bool,
    mods: Vec<String>,
    impls: Vec<String>,
    traits: Vec<String>,
    impl_of: Vec<String>,
    fmt_impls: Vec<bool>,
}

/// Traits whose methods only render or copy their receiver: `Debug` and `Display` read it, `Clone` copies a handle
/// without reading what it points to. A body that acts on a runtime names the token itself.
const INERT_TRAITS: &[&str] = &["Debug", "Display", "Clone"];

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
            trait_decl: self.traits.last().cloned().unwrap_or_default(),
            of_trait: self.impl_of.last().cloned().unwrap_or_default(),
            fmt_impl: self.fmt_impls.last().copied().unwrap_or(false),
            cfg,
            body_cfg: body_cfg.0,
            has_self,
            sig: sigt,
            ret: match &sig.output {
                ReturnType::Type(_, t) if !test => tokens_of(&**t),
                _ => Vec::new(),
            },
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

    /// Enters an item's `cfg` and test scope; `leave` restores what `enter` returned.
    fn enter(&mut self, attrs: &[Attribute]) -> (usize, bool) {
        let state = (self.cfg.len(), self.test);
        let cfgs = cfgs_of(attrs);
        if cfgs.iter().any(|c| is_test_cfg(c)) {
            self.test = true;
        }
        self.cfg.extend(cfgs);
        state
    }

    fn leave(&mut self, state: (usize, bool)) {
        self.cfg.truncate(state.0);
        self.test = state.1;
    }

    /// A function body is no impl or trait: an item nested in it has no `Self`.
    fn enter_body(&mut self) {
        self.impls.push(String::new());
        self.traits.push(String::new());
        self.impl_of.push(String::new());
        self.fmt_impls.push(false);
    }

    fn leave_body(&mut self) {
        self.impls.pop();
        self.traits.pop();
        self.impl_of.pop();
        self.fmt_impls.pop();
    }
}

impl<'ast> Visit<'ast> for Collector<'_> {
    fn visit_item_mod(&mut self, m: &'ast ItemMod) {
        let st = self.enter(&m.attrs);
        self.mods.push(m.ident.to_string());
        syn::visit::visit_item_mod(self, m);
        self.mods.pop();
        self.leave(st);
    }
    fn visit_item_impl(&mut self, i: &'ast ItemImpl) {
        let st = self.enter(&i.attrs);
        let tr = i
            .trait_
            .as_ref()
            .and_then(|(_, p, _)| p.segments.last())
            .map(|t| t.ident.to_string());
        self.impls.push(type_target(&i.self_ty));
        self.traits.push(String::new());
        self.impl_of.push(tr.clone().unwrap_or_default());
        if let Some(t) = &tr {
            self.corpus.implements.insert((
                self.ctx.krate.clone(),
                type_target(&i.self_ty),
                t.clone(),
            ));
        }
        self.fmt_impls
            .push(tr.is_some_and(|t| INERT_TRAITS.contains(&t.as_str())));
        syn::visit::visit_item_impl(self, i);
        self.impls.pop();
        self.traits.pop();
        self.impl_of.pop();
        self.fmt_impls.pop();
        self.leave(st);
    }
    fn visit_item_trait(&mut self, t: &'ast ItemTrait) {
        let st = self.enter(&t.attrs);
        self.impls.push(String::new());
        self.traits.push(t.ident.to_string());
        self.impl_of.push(String::new());
        self.fmt_impls.push(false);
        syn::visit::visit_item_trait(self, t);
        self.leave_body();
        self.leave(st);
    }
    fn visit_item_fn(&mut self, f: &'ast ItemFn) {
        let st = self.enter(&f.attrs);
        self.add_fn(&f.attrs, &f.sig, &f.block, f.sig.receiver().is_some());
        self.enter_body();
        syn::visit::visit_item_fn(self, f);
        self.leave_body();
        self.leave(st);
    }
    fn visit_impl_item_fn(&mut self, f: &'ast ImplItemFn) {
        let st = self.enter(&f.attrs);
        self.add_fn(&f.attrs, &f.sig, &f.block, f.sig.receiver().is_some());
        self.enter_body();
        syn::visit::visit_impl_item_fn(self, f);
        self.leave_body();
        self.leave(st);
    }
    fn visit_trait_item_fn(&mut self, f: &'ast TraitItemFn) {
        let st = self.enter(&f.attrs);
        if let Some(b) = &f.default {
            self.add_fn(&f.attrs, &f.sig, b, f.sig.receiver().is_some());
        }
        self.enter_body();
        syn::visit::visit_trait_item_fn(self, f);
        self.leave_body();
        self.leave(st);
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
            let n_tok = n.clone();
            self.corpus
                .fields
                .entry(key.clone())
                .or_default()
                .insert(n, ts.clone());
            self.corpus
                .field_toks
                .entry(key.clone())
                .or_default()
                .insert(n_tok, tokens_of(&f.ty));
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
    fn visit_item_const(&mut self, c: &'ast syn::ItemConst) {
        self.corpus.consts.insert(
            (self.ctx.krate.clone(), c.ident.to_string()),
            tokens_of(&c.ty),
        );
        syn::visit::visit_item_const(self, c);
    }
    fn visit_item_static(&mut self, c: &'ast syn::ItemStatic) {
        self.corpus.consts.insert(
            (self.ctx.krate.clone(), c.ident.to_string()),
            tokens_of(&c.ty),
        );
        syn::visit::visit_item_static(self, c);
    }
    fn visit_item_type(&mut self, t: &'ast syn::ItemType) {
        // an alias hides the type behind its name: no method is narrowed by it
        self.corpus
            .generics
            .insert((self.ctx.krate.clone(), t.ident.to_string()));
        syn::visit::visit_item_type(self, t);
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
    "OnceLock",
    "LazyLock",
    "LazyCell",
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
    "launch",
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
            || matches!(ty, "OnceCell" | "OnceLock" | "LazyLock" | "LazyCell")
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
    // `Token![..]` names a token type
    "Token",
    // the workspace's `attributes!` builds a `Vec<Attribute>` from `name: value` entries; a handler value is an
    // inert closure, a value expression is walked like a `json!` value
    "attributes",
];

/// The arguments of an allow-listed macro as expressions; `None` when they do not parse as such.
fn macro_exprs(name: &str, ts: &TokenStream) -> Option<Vec<syn::Expr>> {
    use syn::parse::Parser;
    use syn::punctuated::Punctuated;
    let list = |input: syn::parse::ParseStream| {
        Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated(input)
    };
    if name == "matches" {
        // `matches!(expr, pattern if guard)`: the expression, and the guard when there is one.
        let p = |input: syn::parse::ParseStream| {
            let e: syn::Expr = input.parse()?;
            let rest: TokenStream = input.parse()?;
            Ok((e, rest))
        };
        let (e, rest) = p.parse2(ts.clone()).ok()?;
        // the pattern is data; a guard after `if` is an expression and is walked
        let mut out = vec![e];
        let toks: Vec<TokenTree> = rest.into_iter().collect();
        if let Some(i) = toks
            .iter()
            .position(|t| matches!(t, TokenTree::Ident(id) if id == "if"))
        {
            out.push(syn::parse2::<syn::Expr>(toks[i + 1..].iter().cloned().collect()).ok()?);
        }
        return Some(out);
    }
    if name == "Token" {
        // `Token![,]` names a token type: its argument is a token, not an expression
        return Some(Vec::new());
    }
    if name == "attributes" {
        let mut it = ts.clone().into_iter();
        it.next()?;
        return match it.next() {
            Some(TokenTree::Group(g))
                if g.delimiter() == Delimiter::Brace && it.next().is_none() =>
            {
                json_exprs(g.stream())
            }
            _ => None,
        };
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
    "trim_matches",
    "trim_start_matches",
    "trim_end_matches",
    "replace",
    "replacen",
    "repeat",
    "matches",
    "rmatches",
    "match_indices",
    "rsplitn",
    "split_terminator",
    "split_ascii_whitespace",
];

/// The call site a `f(..)` or `Type::f(..)` expression is, for reading the declared return type of its callee.
fn callee_site(func: &syn::Expr) -> Option<Site> {
    let syn::Expr::Path(p) = func else {
        return None;
    };
    if p.qself.is_some() {
        return None;
    }
    let mut names = path_names(&p.path);
    while matches!(
        names.first().map(String::as_str),
        Some("crate" | "self" | "super")
    ) && names.len() > 1
    {
        names.remove(0);
    }
    let name = names.pop()?;
    Some(if names.is_empty() {
        Site::Bare(name)
    } else {
        Site::Path {
            prefix: names,
            name,
        }
    })
}

/// Methods whose result has the receiver's declared type (or a reference to it): the result's methods are the
/// receiver's.
const SAME_TYPE_METHODS: &[&str] = &[
    "clone", "to_owned", "as_ref", "as_mut", "as_deref", "cloned", "copied",
];

/// Iterator methods whose closure takes the iterator's item as its first parameter.
const ITEM_CLOSURE_METHODS: &[&str] = &[
    "map",
    "filter",
    "for_each",
    "filter_map",
    "flat_map",
    "find",
    "find_map",
    "any",
    "all",
    "position",
    "take_while",
    "skip_while",
    "inspect",
    "max_by_key",
    "min_by_key",
    "map_while",
    "partition",
];

impl SiteCollector {
    /// Types the identifiers a pattern binds from the value it matches: a plain name has the value's type, `Some(x)`
    /// and `Ok(x)` the type inside the `Option` or `Result`, a tuple pattern the members of the value's tuple.
    fn bind_pat(&mut self, pat: &syn::Pat, r: &Recv, members: Option<&[Recv]>) {
        if matches!(r, Recv::Other) && members.is_none() {
            return;
        }
        match pat {
            syn::Pat::Ident(i) if i.subpat.is_none() && !upper_first(&i.ident.to_string()) => {
                self.typed.insert(i.ident.to_string(), r.clone());
            }
            syn::Pat::Reference(rp) => self.bind_pat(&rp.pat, r, None),
            // a declared type (noted by `visit_pat_type`) is what the name has
            syn::Pat::Type(_) => {}
            syn::Pat::TupleStruct(ts) if ts.elems.len() == 1 => {
                let last = ts.path.segments.last().map(|s| s.ident.to_string());
                if matches!(last.as_deref(), Some("Some" | "Ok")) {
                    self.bind_pat(&ts.elems[0], &Recv::Peel(Box::new(r.clone())), None);
                }
            }
            syn::Pat::Tuple(pt) => {
                for (n, p) in pt.elems.iter().enumerate() {
                    let m = match members {
                        Some(ms) => ms[n].clone(),
                        None => Recv::Elem(Box::new(r.clone()), n),
                    };
                    self.bind_pat(p, &m, None);
                }
            }
            _ => {}
        }
    }
    fn note_typed(&mut self, pat: &syn::Pat, ty: &Type) {
        if let syn::Pat::Ident(i) = pat {
            self.typed
                .insert(i.ident.to_string(), Recv::Typed(tokens_of(ty)));
        }
    }
    fn recv_of(&self, e: &syn::Expr) -> Recv {
        match e {
            syn::Expr::Paren(p) => self.recv_of(&p.expr),
            syn::Expr::Reference(r) => self.recv_of(&r.expr),
            syn::Expr::Path(p) if p.path.is_ident("self") => Recv::SelfValue,
            syn::Expr::Call(c) => match callee_site(&c.func) {
                Some(Site::Bare(n)) if self.bound.contains(&n) => Recv::Other,
                Some(site) => Recv::Ret(Box::new(site)),
                None => Recv::Other,
            },
            syn::Expr::Index(i) => Recv::Index(
                Box::new(self.recv_of(&i.expr)),
                matches!(&*i.index, syn::Expr::Range(_)),
            ),
            syn::Expr::Try(t) => Recv::Peel(Box::new(self.recv_of(&t.expr))),
            syn::Expr::Await(a) => self.recv_of(&a.base),
            syn::Expr::Unary(u) if matches!(u.op, syn::UnOp::Deref(_)) => self.recv_of(&u.expr),
            syn::Expr::Struct(st) => Recv::Typed(vec![st
                .path
                .segments
                .last()
                .map(|s| s.ident.to_string())
                .unwrap_or_default()]),
            syn::Expr::Path(p) => match p.path.get_ident().map(ToString::to_string) {
                Some(n) => self.typed.get(&n).cloned().unwrap_or_else(|| {
                    if !self.bound.contains(&n)
                        && n.chars()
                            .all(|c| c.is_uppercase() || c == '_' || c.is_ascii_digit())
                    {
                        Recv::Const(n)
                    } else {
                        Recv::Other
                    }
                }),
                None => Recv::Other,
            },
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
                    Recv::Other => Recv::Other,
                    base => Recv::Field(Box::new(base), member_name(m)),
                },
            },
            // a comparison or a logical operator yields a `bool`, whatever the operands
            syn::Expr::Binary(b)
                if matches!(
                    b.op,
                    syn::BinOp::Eq(_)
                        | syn::BinOp::Ne(_)
                        | syn::BinOp::Lt(_)
                        | syn::BinOp::Le(_)
                        | syn::BinOp::Gt(_)
                        | syn::BinOp::Ge(_)
                        | syn::BinOp::And(_)
                        | syn::BinOp::Or(_)
                ) =>
            {
                Recv::Std(String::new())
            }
            syn::Expr::MethodCall(m)
                if matches!(
                    m.method.to_string().as_str(),
                    "unwrap" | "expect" | "unwrap_or_default" | "unwrap_or" | "unwrap_or_else"
                ) =>
            {
                Recv::Peel(Box::new(self.recv_of(&m.receiver)))
            }
            syn::Expr::MethodCall(m) => Recv::Ret(Box::new(Site::Method {
                recv: self.recv_of(&m.receiver),
                name: m.method.to_string(),
            })),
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
        // a binding hides what the name was before, in this scope
        let name = p.ident.to_string();
        self.typed.remove(&name);
        self.bound.insert(name);
        syn::visit::visit_pat_ident(self, p);
    }
    fn visit_local(&mut self, l: &'ast syn::Local) {
        // `let x = Type::new(..)` / `let x = Type { .. }` / `let x = f(..)`: x has the type the initializer has. The
        // initializer is read before the pattern rebinds the name.
        let init_recv = l.init.as_ref().map(|init| {
            self.visit_expr(&init.expr);
            if let Some((_, d)) = &init.diverge {
                self.visit_expr(d);
            }
            self.recv_of(&init.expr)
        });
        let members = match (&l.pat, l.init.as_ref().map(|i| &*i.expr)) {
            (syn::Pat::Tuple(pt), Some(syn::Expr::Tuple(et)))
                if et.elems.len() == pt.elems.len() =>
            {
                Some(et.elems.iter().map(|e| self.recv_of(e)).collect::<Vec<_>>())
            }
            _ => None,
        };
        self.visit_pat(&l.pat);
        if let (syn::Pat::Ident(i), Some(init)) = (&l.pat, &l.init) {
            if matches!(&*init.expr, syn::Expr::Closure(_)) {
                self.closures.insert(i.ident.to_string());
            }
        }
        if let Some(r) = init_recv {
            self.bind_pat(&l.pat, &r, members.as_deref());
        }
    }
    fn visit_expr_match(&mut self, m: &'ast syn::ExprMatch) {
        self.visit_expr(&m.expr);
        let scrut = self.recv_of(&m.expr);
        for arm in &m.arms {
            let saved = self.typed.clone();
            self.visit_pat(&arm.pat);
            self.bind_pat(&arm.pat, &scrut, None);
            if let Some((_, g)) = &arm.guard {
                self.visit_expr(g);
            }
            self.visit_expr(&arm.body);
            self.typed = saved;
        }
    }
    fn visit_expr_let(&mut self, l: &'ast syn::ExprLet) {
        self.visit_expr(&l.expr);
        let r = self.recv_of(&l.expr);
        self.visit_pat(&l.pat);
        self.bind_pat(&l.pat, &r, None);
    }
    fn visit_expr_if(&mut self, e: &'ast syn::ExprIf) {
        // a binding of the condition lasts through the `then` block only
        let saved = self.typed.clone();
        self.visit_expr(&e.cond);
        self.visit_block(&e.then_branch);
        self.typed = saved.clone();
        if let Some((_, other)) = &e.else_branch {
            self.visit_expr(other);
        }
        self.typed = saved;
    }
    fn visit_expr_for_loop(&mut self, e: &'ast syn::ExprForLoop) {
        self.visit_expr(&e.expr);
        let item = Recv::Item(Box::new(self.recv_of(&e.expr)));
        let saved = self.typed.clone();
        self.visit_pat(&e.pat);
        self.bind_pat(&e.pat, &item, None);
        self.visit_block(&e.body);
        self.typed = saved;
    }
    fn visit_pat_type(&mut self, p: &'ast syn::PatType) {
        syn::visit::visit_pat_type(self, p);
        self.note_typed(&p.pat, &p.ty);
    }
    fn visit_block(&mut self, b: &'ast syn::Block) {
        let saved = self.typed.clone();
        syn::visit::visit_block(self, b);
        self.typed = saved;
    }
    fn visit_arm(&mut self, a: &'ast syn::Arm) {
        let saved = self.typed.clone();
        syn::visit::visit_arm(self, a);
        self.typed = saved;
    }
    fn visit_expr_closure(&mut self, c: &'ast syn::ExprClosure) {
        let saved = self.typed.clone();
        syn::visit::visit_expr_closure(self, c);
        self.typed = saved;
    }
    fn visit_expr_while(&mut self, e: &'ast syn::ExprWhile) {
        let saved = self.typed.clone();
        syn::visit::visit_expr_while(self, e);
        self.typed = saved;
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
        self.visit_expr(&m.receiver);
        let item = ITEM_CLOSURE_METHODS
            .contains(&m.method.to_string().as_str())
            .then(|| Recv::Item(Box::new(self.recv_of(&m.receiver))));
        for a in &m.args {
            match (a, &item) {
                (syn::Expr::Closure(c), Some(item)) => {
                    let saved = self.typed.clone();
                    for (n, input) in c.inputs.iter().enumerate() {
                        self.visit_pat(input);
                        if n == 0 {
                            self.bind_pat(input, item, None);
                        }
                    }
                    self.visit_expr(&c.body);
                    self.typed = saved;
                }
                _ => self.visit_expr(a),
            }
        }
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
                if matches!(name.as_str(), "write" | "writeln") {
                    match es.first() {
                        Some(dst) => self.out.push(Site::Write(self.recv_of(dst))),
                        None => self.out.push(Site::Macro(format!("{name}:args"))),
                    }
                }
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
    c.visit_signature(sig);
    for a in &sig.inputs {
        if let syn::FnArg::Typed(t) = a {
            c.note_typed(&t.pat, &t.ty);
        }
    }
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
/// Methods of external value types (a parsed syntax tree, a JSON value, a color, a date, a path, a formatter's
/// builder) that read or convert the receiver and its arguments and act on nothing else: no clock, no IO, no shared
/// state. Each entry names the type family that makes it so; consulted wherever `STD_METHODS` is, and only for a name
/// no function of the crate carries.
const EXTERNAL_METHODS: &[(&str, &str)] = &[
    // syn, proc_macro2, quote: parsed tokens and syntax-tree values
    ("is_ident", "syn::Path: compares its single segment"),
    ("delimiter", "proc_macro2::Group: the group's delimiter"),
    ("stream", "proc_macro2::Group: the group's token stream"),
    ("path", "syn::Attribute and syn::Meta: the attribute's path"),
    ("receiver", "syn::Signature: the `self` parameter, if any"),
    ("as_char", "proc_macro2::Punct: the punctuation character"),
    (
        "spacing",
        "proc_macro2::Punct: whether the next token follows closely",
    ),
    (
        "span_open",
        "proc_macro2::Group: the span of the opening delimiter",
    ),
    (
        "span_close",
        "proc_macro2::Group: the span of the closing delimiter",
    ),
    (
        "span",
        "proc_macro2 and syn: the source span of a token or node",
    ),
    (
        "get_ident",
        "syn::Path: the single segment, if the path is one",
    ),
    (
        "parse_args",
        "syn::Attribute: parses the attribute's own tokens",
    ),
    ("to_token_stream", "quote::ToTokens: renders a syntax node"),
    // serde_json::Value accessors
    ("as_f64", "serde_json::Value: reads the number"),
    ("as_array", "serde_json::Value: reads the array"),
    ("is_null", "serde_json::Value: tests for null"),
    // chrono dates and durations
    ("whole_days", "chrono::Duration: arithmetic on the value"),
    (
        "checked_add_signed",
        "chrono::NaiveDate: arithmetic on the value",
    ),
    ("is_zero", "chrono::Duration: tests the value"),
    // palette colors
    ("into_format", "palette color: converts the component type"),
    (
        "into_components",
        "palette color: splits the value into its components",
    ),
    (
        "with_alpha",
        "palette color: adds an alpha component to the value",
    ),
    ("into_degrees", "palette hue: the angle in degrees"),
    // std types the allow-lists above do not name
    ("len_utf16", "char: the UTF-16 length"),
    ("as_mut_slice", "Vec: borrows its buffer"),
    ("into_owned", "Cow: takes or clones the value"),
    (
        "display",
        "std::path::Path: a Display adapter over the path string",
    ),
    (
        "components",
        "std::path::Path: splits the path string, no filesystem access",
    ),
    (
        "as_os_str",
        "std::path::Path: the path as a string slice, no filesystem access",
    ),
    (
        "is_relative",
        "std::path::Path: inspects the path string, no filesystem access",
    ),
    (
        "file_stem",
        "std::path::Path: splits the path string, no filesystem access",
    ),
    (
        "debug_struct",
        "fmt::Formatter: starts a builder that writes into the formatter",
    ),
    (
        "field",
        "fmt::DebugStruct: writes into the formatter it was built from",
    ),
    (
        "finish_non_exhaustive",
        "fmt::DebugStruct: writes into the formatter it was built from",
    ),
    // dioxus event data
    (
        "modifiers",
        "dioxus keyboard data: the modifier set the event carried",
    ),
    ("ctrl", "dioxus Modifiers: tests one flag of the set"),
    ("meta", "dioxus Modifiers: tests one flag of the set"),
];

/// `Type::name(..)` and `module::name(..)` calls of external crates that build or parse a value from their arguments
/// and act on nothing else: (last path segment before the name, name, why).
const EXTERNAL_PATHS: &[(&str, &str, &str)] = &[
    ("TokenStream", "from_str", "proc_macro2: lexes a string"),
    ("syn", "parse", "syn: parses a token stream"),
    ("syn", "parse2", "syn: parses a token stream"),
    (
        "Punctuated",
        "parse_terminated",
        "syn: parses a token stream",
    ),
    (
        "Path",
        "new",
        "std::path: wraps a string, no filesystem access",
    ),
    (
        "PathBuf",
        "from",
        "std::path: wraps a string, no filesystem access",
    ),
    ("Srgba", "from_color", "palette: converts a color value"),
    ("Color", "from_str", "palette: parses a color string"),
    ("Table", "new", "toml_edit: an empty table"),
    ("DefaultHasher", "new", "std: a hasher with a fixed key"),
    (
        "FormData",
        "new",
        "dioxus: builds the form-data value from its arguments",
    ),
    (
        "Error",
        "custom",
        "serde::de::Error: builds an error from a message",
    ),
    (
        "Parser",
        "new",
        "pulldown_cmark: a lazy parser over a string",
    ),
];

/// Methods of external types that act on something outside the receiver for every external type that carries the
/// name (only a name whose every owner is effectful is listed; `peek` and `borrow` are not: an iterator's and a
/// `Borrow`'s are pure). Consulted for a name no function of the crate carries.
const EFFECTFUL_METHODS: &[(&str, &str)] = &[
    ("exists", "std::path::Path: reads the file system"),
    ("is_dir", "std::path::Path: reads the file system"),
    ("is_file", "std::path::Path: reads the file system"),
    (
        "get_or_init",
        "OnceCell and OnceLock: the first call runs the initializer and stores the value",
    ),
];

/// `module::name(..)` calls of external crates that act on the runtime or the outside: (last path segment before the
/// name, name, why).
const EFFECTFUL_PATHS: &[(&str, &str, &str)] = &[(
    "dioxus_ssr",
    "render_element",
    "dioxus_ssr: builds and runs a VirtualDom",
)];

/// Macros whose value reads the process at run time: `asset!` yields an `Asset` whose `Display` resolves the path
/// from `DIOXUS_CLI_ENABLED` and `DIOXUS_ASSET_ROOT`. A function that calls the macro is effectful.
const EFFECTFUL_MACROS: &[(&str, &str)] = &[(
    "asset",
    "dioxus asset: the path resolves from the environment at run time",
)];

/// Receiver types whose methods read a reactive value (a read subscribes the running scope), whatever the std list
/// says about the method's name. `clone` copies the handle and is judged apart.
const REACTIVE_READ_HEADS: &[&str] = &[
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
];

/// Destination types a `write!` can fill without acting on anything outside the value.
const WRITE_TARGETS: &[&str] = &["Formatter", "String", "Vec"];

fn is_std_method(n: &str) -> bool {
    STD_METHODS.contains(&n) || EXTERNAL_METHODS.iter().any(|(m, _)| *m == n)
}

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
    /// An external item whose effect holds for every type that has an item of that name: the caller is effectful.
    Effect(String),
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
    /// every type name the workspace defines: a struct, an enum, or the target of an impl
    types: HashSet<String>,
}

fn upper_first(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_uppercase)
}

/// What is known of the type of a receiver.
#[derive(Debug)]
enum Ty {
    /// The declared types it may have (tokens each); the receiver is one of them.
    Decl(Vec<Vec<String>>),
    /// A std value; the string names the std method it came from (`impl`: an `impl Iterator` result).
    Std(String),
    Unknown,
}

/// `impl Trait` returns of std traits whose methods are the std methods (a crate type can stand behind them, which
/// the caller checks by name).
const STD_IMPL_TRAITS: &[&str] = &[
    "Iterator",
    "IntoIterator",
    "DoubleEndedIterator",
    "ExactSizeIterator",
];

/// Std wrappers that dereference to their argument: a method not found on the wrapper is the argument's.
const DEREF_WRAPPERS: &[&str] = &["Box", "Rc", "Arc", "Cow", "Ref", "RefMut"];

/// The head of a declared type: the last segment of its leading path, whether the path starts at `Self` or has more
/// segments, and the tokens of the generic arguments. `None` for a `dyn`, `impl`, `fn` or pointer type.
struct Head {
    name: String,
    /// a path of several segments that starts at a type (`Self::Item`, `T::Output`): an associated type
    qualified_assoc: bool,
    args: Vec<Vec<String>>,
}

fn split_head(t: &[String]) -> Option<Head> {
    let mut i = 0;
    while i < t.len() {
        match t[i].as_str() {
            "&" | "mut" => i += 1,
            "'" => i += 2,
            _ => break,
        }
    }
    let first = t.get(i)?;
    if matches!(first.as_str(), "[" | "(") {
        return Some(Head {
            name: first.clone(),
            qualified_assoc: false,
            args: Vec::new(),
        });
    }
    if !first
        .chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        || matches!(
            first.as_str(),
            "dyn" | "impl" | "fn" | "unsafe" | "extern" | "for" | "const"
        )
    {
        return None;
    }
    let start = i;
    let (mut segs, mut name) = (0, String::new());
    while let Some(tok) = t.get(i) {
        name = tok.clone();
        segs += 1;
        i += 1;
        if t.get(i).map(String::as_str) == Some("::") && t.get(i + 1).is_some_and(|n| n != "<") {
            i += 1;
        } else {
            break;
        }
    }
    let assoc = segs > 1 && upper_first(&t[start]);
    let mut args = Vec::new();
    if t.get(i).map(String::as_str) == Some("::") {
        i += 1;
    }
    if t.get(i).map(String::as_str) == Some("<") {
        let (mut depth, mut cur) = (0usize, Vec::new());
        i += 1;
        depth += 1;
        while let Some(tok) = t.get(i) {
            let arrow = tok == ">" && t.get(i.wrapping_sub(1)).is_some_and(|p| p == "-");
            if tok == "<" {
                depth += 1;
            } else if tok == ">" && !arrow {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            if tok == "," && depth == 1 {
                args.push(std::mem::take(&mut cur));
            } else {
                cur.push(tok.clone());
            }
            i += 1;
        }
        args.push(cur);
    }
    Some(Head {
        name,
        qualified_assoc: assoc,
        args,
    })
}

/// The type names a method call on a value of the declared type `t` can reach: the head, and through a dereferencing
/// wrapper the argument's. `None` when the head is a generic parameter, an alias, an associated type, a `dyn` or
/// `impl`, a type that derefs to another, or when `Self` has no impl.
fn heads_of(
    corpus: &Corpus,
    krate: &str,
    impl_target: &str,
    t: &[String],
) -> Option<BTreeSet<String>> {
    let h = split_head(t)?;
    if h.qualified_assoc {
        return None;
    }
    let name = if h.name == "Self" {
        if impl_target.is_empty() {
            return None;
        }
        impl_target.to_string()
    } else {
        h.name.clone()
    };
    let k = |n: &str| (krate.to_string(), n.to_string());
    if corpus.generics.contains(&k(&name))
        || corpus
            .implements
            .contains(&(krate.to_string(), name.clone(), "Deref".to_string()))
        || corpus
            .implements
            .contains(&(krate.to_string(), name.clone(), "DerefMut".to_string()))
    {
        return None;
    }
    let mut out = BTreeSet::from([name.clone()]);
    if DEREF_WRAPPERS.contains(&name.as_str()) {
        let inner = h.args.first()?;
        out.extend(heads_of(corpus, krate, impl_target, inner)?);
    }
    Some(out)
}

/// `Option<T>` and `Result<T, E>` to `T`: what `?`, `unwrap` and `expect` leave.
fn peel(t: &[String]) -> Option<Vec<String>> {
    let h = split_head(t)?;
    (matches!(h.name.as_str(), "Option" | "Result") && !h.args.is_empty())
        .then(|| h.args[0].clone())
}

/// The element type of a `Vec<T>`, `[T]`, `[T; N]` or `VecDeque<T>`; with `range` the slice itself (kept when the
/// type is one of those, `None` otherwise).
fn element(t: &[String], range: bool) -> Option<Vec<String>> {
    let h = split_head(t)?;
    match h.name.as_str() {
        "[" => {
            let close = t.iter().rposition(|x| x == "]")?;
            let open = t.iter().position(|x| x == "[")?;
            let mut inner = &t[open + 1..close];
            if let Some(semi) = inner.iter().rposition(|x| x == ";") {
                inner = &inner[..semi];
            }
            Some(inner.to_vec())
        }
        "Vec" | "VecDeque" if !h.args.is_empty() => Some(h.args[0].clone()),
        "str" | "String" if range => Some(vec!["str".to_string()]),
        _ => None,
    }
}

/// The marker type of a value of an external crate: no method of the workspace is its.
const EXTERNAL: &str = "$External";

/// The result of a lookup on a std collection of declared elements: `get`, `first`, `pop` and the like return an
/// `Option` of the element.
fn collection_ret(recv: &Ty, name: &str) -> Option<Ty> {
    let Ty::Decl(ds) = recv else {
        return None;
    };
    let out: Option<Vec<Vec<String>>> = ds
        .iter()
        .map(|d| {
            let h = split_head(d)?;
            let elem = match (h.name.as_str(), name) {
                (
                    "Vec" | "VecDeque" | "[",
                    "get" | "get_mut" | "first" | "last" | "first_mut" | "last_mut" | "pop"
                    | "pop_front" | "pop_back" | "front" | "back",
                ) => item_of(d)?,
                ("HashMap" | "BTreeMap", "get" | "get_mut" | "remove") => h.args.get(1)?.clone(),
                (
                    ITER,
                    "next" | "last" | "nth" | "find" | "min" | "max" | "min_by_key" | "max_by_key"
                    | "next_back",
                ) => h.args.first()?.clone(),
                _ => return None,
            };
            let mut v = vec!["Option".to_string(), "<".to_string()];
            v.extend(elem);
            v.push(">".to_string());
            Some(v)
        })
        .collect();
    out.map(Ty::Decl)
}

/// The marker type of an iterator over `T`: `$Iter<T>`. No source type is spelled so; its methods are std's.
const ITER: &str = "$Iter";

/// What a loop or an iterator closure binds when it walks a value of the declared type `t`: the element of a
/// collection, the item of a `$Iter`, the key and value of a map as a tuple.
fn item_of(t: &[String]) -> Option<Vec<String>> {
    let h = split_head(t)?;
    match h.name.as_str() {
        ITER | "Vec" | "VecDeque" | "HashSet" | "BTreeSet" | "BinaryHeap" | "Option" => {
            h.args.first().cloned()
        }
        "[" => element(t, false),
        "HashMap" | "BTreeMap" if h.args.len() == 2 => {
            let mut v = vec!["(".to_string()];
            v.extend(h.args[0].clone());
            v.push(",".to_string());
            v.extend(h.args[1].clone());
            v.push(")".to_string());
            Some(v)
        }
        _ => None,
    }
}

fn iter_of(item: Vec<String>) -> Vec<String> {
    let mut v = vec![ITER.to_string(), "<".to_string()];
    v.extend(item);
    v.push(">".to_string());
    v
}

/// The type of `recv.name()` when `name` starts or continues an iterator over declared elements.
fn iter_ty(recv: &Ty, name: &str) -> Option<Ty> {
    let Ty::Decl(ds) = recv else {
        return None;
    };
    let out: Option<Vec<Vec<String>>> = ds
        .iter()
        .map(|d| {
            let h = split_head(d)?;
            let is_iter = h.name == ITER;
            match name {
                "iter" | "iter_mut" | "into_iter" | "drain" if !is_iter => item_of(d).map(iter_of),
                "values" | "values_mut" if matches!(h.name.as_str(), "HashMap" | "BTreeMap") => {
                    h.args.get(1).cloned().map(iter_of)
                }
                "keys" if matches!(h.name.as_str(), "HashMap" | "BTreeMap") => {
                    h.args.first().cloned().map(iter_of)
                }
                "filter" | "skip" | "take" | "rev" | "skip_while" | "take_while" | "peekable"
                | "cloned" | "copied" | "inspect" | "by_ref" | "step_by" | "fuse" | "chain"
                | "cycle"
                    if is_iter =>
                {
                    Some(d.clone())
                }
                "filter" | "take" | "or" | "or_else" | "xor" | "inspect" if h.name == "Option" => {
                    Some(d.clone())
                }
                "enumerate" if is_iter => {
                    let mut v = vec!["(".to_string(), "usize".to_string(), ",".to_string()];
                    v.extend(h.args.first()?.clone());
                    v.push(")".to_string());
                    Some(iter_of(v))
                }
                _ => None,
            }
        })
        .collect();
    out.map(Ty::Decl)
}

/// The `n`th member of a tuple type `(A, B, ..)`.
fn tuple_member(t: &[String], n: usize) -> Option<Vec<String>> {
    let open = t.iter().position(|x| x == "(")?;
    if t[..open].iter().any(|x| x != "&" && x != "mut") {
        return None;
    }
    let (mut depth, mut cur, mut members) = (0usize, Vec::new(), Vec::new());
    for (i, tok) in t.iter().enumerate().skip(open) {
        match tok.as_str() {
            "(" | "<" | "[" => {
                depth += 1;
                if depth > 1 {
                    cur.push(tok.clone());
                }
            }
            ")" | ">" | "]" => {
                if tok == ">" && i > 0 && t[i - 1] == "-" {
                    cur.push(tok.clone());
                    continue;
                }
                depth -= 1;
                if depth == 0 {
                    if !cur.is_empty() {
                        members.push(std::mem::take(&mut cur));
                    }
                    break;
                }
                cur.push(tok.clone());
            }
            "," if depth == 1 => members.push(std::mem::take(&mut cur)),
            _ => cur.push(tok.clone()),
        }
    }
    members.into_iter().nth(n)
}

/// The declared type of a function's result: `Self` read as the impl's type.
fn ret_decl(c: &Rec) -> Ty {
    let toks = &c.ret;
    if toks.is_empty() || toks.iter().any(|t| t == "dyn") {
        return Ty::Unknown;
    }
    if let Some(i) = toks.iter().position(|t| t == "impl") {
        return if toks
            .get(i + 1)
            .is_some_and(|t| STD_IMPL_TRAITS.contains(&t.as_str()))
            && toks.iter().filter(|t| *t == "impl").count() == 1
        {
            Ty::Std("impl".to_string())
        } else {
            Ty::Unknown
        };
    }
    let mut out = Vec::with_capacity(toks.len());
    for (i, t) in toks.iter().enumerate() {
        if t == "Self" && toks.get(i + 1).map(String::as_str) != Some("::") {
            if c.impl_target.is_empty() {
                return Ty::Unknown;
            }
            out.push(c.impl_target.clone());
        } else {
            out.push(t.clone());
        }
    }
    Ty::Decl(vec![out])
}

/// The type of a call's result from the declared return types of the callees; `Unknown` unless every callee's return
/// type is known and of one sort.
fn union_ret(corpus: &Corpus, cands: &[usize]) -> Ty {
    let (mut decls, mut std) = (Vec::new(), false);
    if cands.is_empty() {
        return Ty::Unknown;
    }
    for &i in cands {
        match ret_decl(&corpus.recs[i]) {
            Ty::Decl(d) => decls.extend(d),
            Ty::Std(_) => std = true,
            Ty::Unknown => return Ty::Unknown,
        }
    }
    match (decls.is_empty(), std) {
        (false, false) => Ty::Decl(decls),
        (true, true) => Ty::Std("impl".to_string()),
        _ => Ty::Unknown,
    }
}

/// The declared types of the field reached by `chain` from a value of the declared types `start`; `None` when a link
/// is not a named field of a struct of the crate.
fn field_chain(
    corpus: &Corpus,
    krate: &str,
    impl_target: &str,
    start: &[Vec<String>],
    chain: &[String],
) -> Option<Vec<Vec<String>>> {
    let mut cur: Vec<Vec<String>> = start.to_vec();
    for f in chain {
        let mut next = Vec::new();
        for t in &cur {
            for h in heads_of(corpus, krate, impl_target, t)? {
                if DEREF_WRAPPERS.contains(&h.as_str()) {
                    continue;
                }
                next.push(
                    corpus
                        .field_toks
                        .get(&(krate.to_string(), h))
                        .and_then(|m| m.get(f))?
                        .clone(),
                );
            }
        }
        cur = next;
    }
    Some(cur)
}

fn recv_ty(corpus: &Corpus, ix: &Index, r: &Rec, recv: &Recv) -> Ty {
    let own = vec![vec![r.impl_target.clone()]];
    let chain = |start: &[Vec<String>], c: &[String]| {
        field_chain(corpus, &r.krate, &r.impl_target, start, c).map_or(Ty::Unknown, Ty::Decl)
    };
    match recv {
        Recv::SelfValue if r.impl_target.is_empty() => Ty::Unknown,
        Recv::SelfValue => Ty::Decl(own),
        Recv::SelfField(c) if r.impl_target.is_empty() => {
            let _ = c;
            Ty::Unknown
        }
        Recv::SelfField(c) => chain(&own, c),
        Recv::FieldOf(t, c) => chain(std::slice::from_ref(t), c),
        Recv::Typed(t) => Ty::Decl(vec![t.clone()]),
        Recv::Std(v) => Ty::Std(v.clone()),
        Recv::Const(n) => corpus
            .consts
            .get(&(r.krate.clone(), n.clone()))
            .map_or(Ty::Unknown, |t| Ty::Decl(vec![t.clone()])),
        Recv::Ret(site) => ret_ty(corpus, ix, r, site),
        Recv::Peel(inner) => match recv_ty(corpus, ix, r, inner) {
            Ty::Decl(ds) => ds
                .iter()
                .map(|d| peel(d))
                .collect::<Option<Vec<_>>>()
                .map_or(Ty::Unknown, Ty::Decl),
            _ => Ty::Unknown,
        },
        Recv::Index(base, range) => match recv_ty(corpus, ix, r, base) {
            Ty::Decl(ds) => ds
                .iter()
                .map(|d| element(d, *range))
                .collect::<Option<Vec<_>>>()
                .map_or(Ty::Unknown, |v| {
                    if *range {
                        Ty::Std(String::new())
                    } else {
                        Ty::Decl(v)
                    }
                }),
            Ty::Std(v) if *range => Ty::Std(v),
            _ => Ty::Unknown,
        },
        Recv::Field(inner, f) => match recv_ty(corpus, ix, r, inner) {
            Ty::Decl(ds) => chain(&ds, std::slice::from_ref(f)),
            _ => Ty::Unknown,
        },
        Recv::Item(inner) => match recv_ty(corpus, ix, r, inner) {
            Ty::Decl(ds) => ds
                .iter()
                .map(|d| item_of(d))
                .collect::<Option<Vec<_>>>()
                .map_or(Ty::Unknown, Ty::Decl),
            _ => Ty::Unknown,
        },
        Recv::Elem(inner, n) => match recv_ty(corpus, ix, r, inner) {
            Ty::Decl(ds) => ds
                .iter()
                .map(|d| tuple_member(d, *n))
                .collect::<Option<Vec<_>>>()
                .map_or(Ty::Unknown, Ty::Decl),
            _ => Ty::Unknown,
        },
        Recv::Other => Ty::Unknown,
    }
}

/// The type names of every alternative of a declared type; `None` when one has no usable head.
fn heads_all(corpus: &Corpus, r: &Rec, ds: &[Vec<String>]) -> Option<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    for d in ds {
        out.extend(heads_of(corpus, &r.krate, &r.impl_target, d)?);
    }
    Some(out)
}

fn reaches(corpus: &Corpus, c: &Rec, types: &BTreeSet<String>) -> bool {
    if !c.impl_target.is_empty() {
        // a blanket impl (`impl<T: Bound> Trait for T`) reaches every type
        return types.contains(&c.impl_target)
            || corpus
                .generics
                .contains(&(c.krate.clone(), c.impl_target.clone()));
    }
    // a trait's default method reaches the types that implement the trait and the trait's own names
    c.trait_decl.is_empty()
        || types.contains(&c.trait_decl)
        || types.iter().any(|t| {
            corpus
                .implements
                .contains(&(c.krate.clone(), t.clone(), c.trait_decl.clone()))
        })
}

fn methods_of(
    corpus: &Corpus,
    ix: &Index,
    r: &Rec,
    name: &str,
    types: &BTreeSet<String>,
) -> Vec<usize> {
    let pick = |v: Option<&Vec<usize>>| -> Vec<usize> {
        v.map(|v| {
            v.iter()
                .copied()
                .filter(|&i| {
                    let c = &corpus.recs[i];
                    c.has_self && reaches(corpus, c, types)
                })
                .collect()
        })
        .unwrap_or_default()
    };
    let own = pick(ix.by_name.get(&(r.krate.clone(), name.to_string())));
    if own.is_empty() && !is_std_method(name) {
        pick(ix.any_crate.get(name))
    } else {
        own
    }
}

fn ret_ty(corpus: &Corpus, ix: &Index, r: &Rec, site: &Site) -> Ty {
    let own_free = |name: &str, keep: &dyn Fn(&Rec) -> bool| -> Vec<usize> {
        ix.by_name
            .get(&(r.krate.clone(), name.to_string()))
            .map(|v| {
                v.iter()
                    .copied()
                    .filter(|&i| keep(&corpus.recs[i]))
                    .collect()
            })
            .unwrap_or_default()
    };
    match site {
        Site::Method { recv, name } => {
            let inner = recv_ty(corpus, ix, r, recv);
            if SAME_TYPE_METHODS.contains(&name.as_str()) {
                return inner;
            }
            if let Some(t) = iter_ty(&inner, name) {
                return t;
            }
            if let Some(t) = collection_ret(&inner, name) {
                return t;
            }
            if let Ty::Decl(ds) = &inner {
                // an external value type's accessor returns an external value: no crate method is its
                if EXTERNAL_METHODS.iter().any(|(m, _)| m == name)
                    && !ix.by_name.contains_key(&(r.krate.clone(), name.clone()))
                    && heads_all(corpus, r, ds)
                        .is_some_and(|hs| hs.iter().all(|h| !ix.types.contains(h)))
                {
                    return Ty::Decl(vec![vec![EXTERNAL.to_string()]]);
                }
            }
            if STD_RESULT_METHODS.contains(&name.as_str()) {
                return Ty::Std(name.clone());
            }
            match inner {
                Ty::Decl(ds) => heads_all(corpus, r, &ds).map_or(Ty::Unknown, |ts| {
                    union_ret(corpus, &methods_of(corpus, ix, r, name, &ts))
                }),
                _ => Ty::Unknown,
            }
        }
        Site::Bare(name) => {
            let free = own_free(name, &|c| !c.has_self && c.impl_target.is_empty());
            let same: Vec<usize> = free
                .iter()
                .copied()
                .filter(|&i| corpus.recs[i].file == r.file)
                .collect();
            let cands = if same.is_empty() { free } else { same };
            if !cands.is_empty() {
                union_ret(corpus, &cands)
            } else if upper_first(name) {
                Ty::Decl(vec![vec![name.clone()]])
            } else {
                Ty::Unknown
            }
        }
        Site::Path { prefix, name } => {
            let last = prefix.last().map_or("", String::as_str);
            if upper_first(last) {
                let ty = if last == "Self" {
                    r.impl_target.as_str()
                } else {
                    last
                };
                let cands = own_free(name, &|c| c.impl_target == ty);
                if !cands.is_empty() {
                    union_ret(corpus, &cands)
                } else {
                    // a constructor of a type outside the crate's own functions: that type
                    Ty::Decl(vec![vec![ty.to_string()]])
                }
            } else {
                let cands = own_free(name, &|c| {
                    !c.has_self && c.impl_target.is_empty() && c.module == last
                });
                union_ret(corpus, &cands)
            }
        }
        Site::Dynamic(_) | Site::Macro(_) | Site::Write(_) => Ty::Unknown,
    }
}

/// `syn::visit::visit_*(v, node)` and the default `v.visit_*(node)` walk a syntax tree and call back into the
/// visitor's own `visit_*` methods: they are as pure as every method of the crate's `impl Visit` / `impl VisitMut`
/// blocks. `None` when the name is not one of the walkers or the crate defines it itself.
fn syn_visit(corpus: &Corpus, ix: &Index, r: &Rec, name: &str, walker_path: bool) -> Option<Res> {
    if !(name.starts_with("visit_") || name.starts_with("visit_mut_")) {
        return None;
    }
    if !walker_path
        && ix
            .by_name
            .contains_key(&(r.krate.clone(), name.to_string()))
    {
        return None;
    }
    let cands: Vec<usize> = corpus
        .recs
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c.krate == r.krate
                && matches!(c.of_trait.as_str(), "Visit" | "VisitMut")
                && c.kind != Kind::Test
        })
        .map(|(i, _)| i)
        .collect();
    Some(if cands.is_empty() {
        Res::Ok
    } else {
        Res::Cands(cands, "syn-visit".to_string(), true)
    })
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
    let named_method = |name: &str| named_in(name, &|c| c.has_self, !is_std_method(name));
    let std_method = is_std_method;
    match site {
        Site::Dynamic(d) => Res::Unresolved(format!("dynamic:{d}")),
        Site::Macro(m) if EFFECTFUL_MACROS.iter().any(|(n, _)| n == m) => {
            Res::Effect(format!("macro:{m}"))
        }
        Site::Macro(m) => Res::Unresolved(format!("macro:{m}")),
        Site::Write(recv) => match recv_ty(corpus, ix, r, recv) {
            Ty::Std(_) => Res::Ok,
            Ty::Decl(ds) => match heads_all(corpus, r, &ds) {
                Some(hs)
                    if !hs.is_empty() && hs.iter().all(|h| WRITE_TARGETS.contains(&h.as_str())) =>
                {
                    Res::Ok
                }
                _ => Res::Unresolved("write-target".to_string()),
            },
            Ty::Unknown => Res::Unresolved("write-target".to_string()),
        },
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
            match recv_ty(corpus, ix, r, recv) {
                Ty::Std(via) if via == "impl" => {
                    // a crate type can stand behind `impl Iterator`: a crate method of that name is as possible
                    if own.is_empty() && std_method(name) {
                        return Res::Ok;
                    }
                }
                Ty::Std(via) => {
                    if std_method(name) && (via.is_empty() || named_method(via.as_str()).is_empty())
                    {
                        return Res::Ok;
                    }
                }
                Ty::Decl(ds) => {
                    // a call on a trait object runs whichever impl stands behind it: no name settles it
                    // (cloning an `Rc` or `Arc` of one copies the pointer)
                    let rc_clone = name == "clone"
                        && ds.iter().all(|d| {
                            split_head(d).is_some_and(|h| matches!(h.name.as_str(), "Rc" | "Arc"))
                        });
                    if !rc_clone && ds.iter().any(|d| d.iter().any(|t| t == "dyn")) {
                        return Res::Unresolved(format!("dyn:{name}"));
                    }
                    if let Some(types) = heads_all(corpus, r, &ds) {
                        let narrowed = methods_of(corpus, ix, r, name, &types);
                        if !narrowed.is_empty() {
                            return Res::Cands(narrowed, name.clone(), false);
                        }
                        if name != "clone"
                            && types
                                .iter()
                                .any(|h| REACTIVE_READ_HEADS.contains(&h.as_str()))
                        {
                            return Res::Effect(format!("reactive-read:{name}"));
                        }
                        if std_method(name) {
                            return Res::Ok;
                        }
                    }
                }
                Ty::Unknown => {}
            }
            if let Some(v) = syn_visit(corpus, ix, r, name, false) {
                return v;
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
            if !own.is_empty()
                && !std_method(name)
                && own
                    .iter()
                    .all(|&i| corpus.recs[i].file == r.file && corpus.recs[i].line == r.line)
            {
                // the only function of that name is the caller: the call is not resolved by reaching itself
                Res::Unresolved(format!("self-only:{name}"))
            } else if !own.is_empty() {
                // the receiver's type is not known: a std method of that name is as possible as the crate's
                Res::Cands(own, name.clone(), std_method(name))
            } else if std_method(name) {
                Res::Ok
            } else if EFFECTFUL_METHODS.iter().any(|(m, _)| m == name) {
                Res::Effect(name.clone())
            } else {
                Res::Unresolved(format!("method:{name}"))
            }
        }
        Site::Path { prefix, name } => {
            let first = prefix.first().map_or("", String::as_str);
            let last = prefix.last().map_or("", String::as_str);
            if matches!(last, "visit" | "visit_mut") {
                if let Some(v) = syn_visit(corpus, ix, r, name, true) {
                    return v;
                }
            }
            if EFFECTFUL_PATHS
                .iter()
                .any(|(l, n, _)| l == &last && n == name)
            {
                return Res::Effect(format!("{last}::{name}"));
            }
            if EXTERNAL_PATHS
                .iter()
                .any(|(l, n, _)| l == &last && n == name)
            {
                let local = ix
                    .by_name
                    .get(&(r.krate.clone(), name.clone()))
                    .is_some_and(|v| {
                        v.iter().any(|&i| {
                            corpus.recs[i].impl_target == last || corpus.recs[i].module == last
                        })
                    });
                if !local {
                    return Res::Ok;
                }
            }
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
                } else if !free.is_empty() && ix.modules.iter().any(|(_, m)| m == last) {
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
            Res::Effect(why) => {
                eff.get_or_insert(format!("calls-external:{why}"));
            }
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
            // `Self::Item` names an associated type, not the crate's struct of that name
            let assoc = i >= 2 && r.sig[i - 1] == "::" && r.sig[i - 2] == "Self";
            if is_react(&r.krate, tok) && at(&r.sig, i + 1) != "=" && !assoc {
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
        types: corpus
            .structs
            .keys()
            .map(|(_, n)| n.clone())
            .chain(corpus.implements.iter().map(|(_, t, _)| t.clone()))
            .collect(),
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
        if !r.impl_target.is_empty() {
            ix.types.insert(r.impl_target.clone());
        }
        // a directory of the file's path is a module a `pub use` can name
        for part in Path::new(&r.file).components() {
            let part = part.as_os_str().to_string_lossy();
            ix.modules
                .insert((r.krate.clone(), part.trim_end_matches(".rs").to_string()));
        }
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
    // `ITEM_TABLE_WHY=<path substring>` prints how each call site of the matching functions resolved.
    if let Ok(w) = std::env::var("ITEM_TABLE_WHY") {
        for (r, rs) in corpus.recs.iter().zip(&resolved) {
            if r.path.contains(&w) {
                for (site, res) in r.sites.iter().zip(rs) {
                    let how = match res {
                        Res::Ok => "ok".to_string(),
                        Res::Cands(c, l, amb) => format!("cands {l} x{} amb={amb}", c.len()),
                        Res::Effect(w) => format!("effect {w}"),
                        Res::Unresolved(w) => format!("unresolved {w}"),
                    };
                    eprintln!("why {}:{} {site:?} -> {how}", r.file, r.line);
                }
            }
        }
    }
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
            traits: Vec::new(),
            impl_of: Vec::new(),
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
            "struct E { n: u8 }\nimpl Clone for E { fn clone(&self) -> Self { spawn(async {}); E { n: self.n } } }\n#[derive(Clone)]\nstruct D { n: u8 }\nfn typed_derived(d: &D) -> D { d.clone() }\nfn typed_effectful(e: &E) -> E { e.clone() }\nfn through_closure(xs: &[E]) -> usize { xs.iter().map(|e| e.clone()).count() }\nfn untyped(xs: &[E]) -> usize { let c = if xs.is_empty() { xs } else { xs }; c.iter().map(|e| e.clone()).count() }\n",
        )]);
        assert_eq!(kind_of(&t, "typed_derived"), "pure");
        assert_eq!(kind_of(&t, "typed_effectful"), "effectful");
        assert_eq!(kind_of(&t, "through_closure"), "effectful");
        assert_eq!(kind_of(&t, "untyped"), "unknown");
        let safe = table_of(&[(
            "src/lib.rs",
            "struct P { n: u8 }\nimpl Clone for P { fn clone(&self) -> Self { P { n: self.n } } }\nfn untyped(xs: Vec<P>) -> usize { xs.iter().map(|e| e.clone()).count() }\n",
        )]);
        assert_eq!(kind_of(&safe, "untyped"), "pure");
    }

    const TYPED: &str = "struct W { n: u8 }
impl W { fn is_empty(&self) -> bool { self.n == 0 } fn new() -> Self { W { n: 0 } } fn pair(&self) -> (W, u8) { (W { n: 1 }, 2) } fn each(&self) -> impl Iterator<Item = W> { std::iter::empty() } }
struct D { n: u8 }
impl D { fn is_empty(&self) -> bool { spawn(async {}); self.n == 0 } }
fn make() -> W { W::new() }
fn make_d() -> D { D { n: 0 } }
fn by_return() -> bool { let w = make(); w.is_empty() }
fn by_chain() -> bool { W::new().is_empty() }
fn by_tuple() -> bool { let (a, _b) = (make(), 1); a.is_empty() }
fn by_elem() -> bool { let (a, _b) = make().pair(); a.is_empty() }
fn by_for(ws: Vec<W>) -> usize { let mut n = 0; for w in ws.iter() { if w.is_empty() { n += 1; } } n }
fn by_closure(ws: &[W]) -> usize { ws.iter().filter(|w| w.is_empty()).count() }
fn by_match(o: Option<W>) -> bool { match o { Some(w) => w.is_empty(), None => true } }
fn by_if_let(o: Option<W>) -> bool { if let Some(w) = o { w.is_empty() } else { true } }
fn by_impl_iter(w: &W) -> usize { w.each().count() }
fn shadowed() -> bool { let x = make_d(); let x = make(); x.is_empty() }
fn leaks_scope() -> bool { let c = make_d(); { let c = make(); let _ = c.is_empty(); } c.is_empty() }
fn else_branch(o: Option<W>) -> bool { let w = make_d(); if let Some(w) = o { let _ = w.is_empty(); } else { return w.is_empty(); } true }
fn generic<T: Sized>(x: T) -> bool { x.is_empty() }
";

    #[test]
    fn a_receiver_takes_the_type_a_declaration_gives_it() {
        let t = table_of(&[("src/lib.rs", TYPED)]);
        for pure in [
            "by_return",
            "by_chain",
            "by_tuple",
            "by_elem",
            "by_for",
            "by_closure",
            "by_match",
            "by_if_let",
            "by_impl_iter",
            "shadowed",
        ] {
            assert_eq!(kind_of(&t, pure), "pure", "{pure}");
        }
        // a binding ends with its scope: after the block `c` is the effectful struct again
        assert_eq!(kind_of(&t, "leaks_scope"), "effectful");
        assert_eq!(kind_of(&t, "else_branch"), "effectful");
        // a generic parameter says nothing of its methods
        assert_eq!(kind_of(&t, "generic"), "unknown");
    }

    #[test]
    fn external_names_nested_fns_and_inert_trait_impls_resolve() {
        let t = table_of(&[(
            "src/lib.rs",
            "struct H { s: Signal<u8> }
impl Clone for H { fn clone(&self) -> Self { H { s: self.s } } }
struct Item { s: Signal<u8> }
struct It { n: u8 }
impl Iterator for It { type Item = u8; fn next(&mut self) -> Option<Self::Item> { None } }
struct X;
impl X { fn outer(&self) -> u8 { fn helper() -> u8 { 1 } helper() } }
fn is_a(p: &syn::Path) -> bool { p.is_ident(\"a\") }
fn spawns(x: u8) -> bool { spawn(async {}); x > 0 }
fn guarded(k: u8) -> bool { matches!(k, x if spawns(x)) }
fn attrs(v: u8) -> Vec<Attribute> { attributes!(div { \"data-x\": v.to_string() }) }
fn path_value() -> std::path::PathBuf { PathBuf::from(\"a\") }
fn unlisted(p: &syn::Path) -> bool { p.is_something_else() }
",
        )]);
        assert_eq!(kind_of(&t, "clone"), "pure");
        assert_eq!(kind_of(&t, "next"), "pure");
        assert_eq!(kind_of(&t, "outer"), "pure");
        assert_eq!(kind_of(&t, "is_a"), "pure");
        assert_eq!(kind_of(&t, "guarded"), "effectful");
        assert_eq!(kind_of(&t, "attrs"), "pure");
        assert_eq!(kind_of(&t, "path_value"), "pure");
        assert_eq!(kind_of(&t, "unlisted"), "unknown");
    }

    #[test]
    fn a_run_time_resolved_value_a_reactive_read_a_trait_object_and_a_write_target_are_not_pure() {
        let t = table_of(&[(
            "src/lib.rs",
            "trait Flag { fn flag(self) -> bool; }
struct Signal<T>(T);
impl Flag for Signal<bool> { fn flag(self) -> bool { self.cloned() } }
fn flag_of<F: Flag>(f: F) -> bool { f.flag() }
fn bundled() -> String { asset!(\"/a.png\").to_string() }
trait Document { fn set_title(&self, t: &str); }
struct Head { inner: Rc<dyn Document> }
impl Head { fn set_title(&self, t: &str) { self.inner.set_title(t) } }
struct Plain { n: u8 }
impl Plain { fn cloned(&self) -> u8 { self.n } fn pure_read(&self) -> u8 { self.cloned() } }
fn shows(f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, \"x\") }
fn fills(s: &mut String) { let _ = write!(s, \"x\"); }
fn to_file(f: &mut File) { let _ = write!(f, \"x\"); }
fn to_anything(w: &mut impl Write) { let _ = writeln!(w, \"x\"); }
static CACHE: LazyLock<u8> = LazyLock::new(|| 1);
fn reads_cache() -> u8 { *CACHE }
",
        )]);
        assert_eq!(kind_of(&t, "flag"), "effectful");
        assert_eq!(kind_of(&t, "bundled"), "effectful");
        assert_eq!(kind_of(&t, "set_title"), "unknown");
        assert_eq!(kind_of(&t, "pure_read"), "pure");
        assert_eq!(kind_of(&t, "shows"), "pure");
        assert_eq!(kind_of(&t, "fills"), "pure");
        assert_eq!(kind_of(&t, "to_file"), "unknown");
        assert_eq!(kind_of(&t, "to_anything"), "unknown");
        assert_eq!(kind_of(&t, "reads_cache"), "effectful");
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
