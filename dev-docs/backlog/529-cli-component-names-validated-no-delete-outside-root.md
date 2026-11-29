---
id: 529
title: "The CLI validates component names and never deletes outside the components root"
status: "On main since PR #203 (the batch of 2026-11-27). cli/src/name.rs holds ComponentName ([a-z0-9_]+)…"
size: "S: one type, its three entry points and…"
area: tooling
updated: 2026-11-19
---

# Row 529: The CLI validates component names and never deletes outside the components root

## Item

`shadcn-dioxus remove` joins the typed name onto the components root and calls `remove_dir_all` (`cli/src/add.rs:517-523`);
`add --force` does the same with the registry's `component.name` (`add.rs:216`); `cli/src/manifest.rs` types
`Component.name` as a bare `String`. `remove -- ..` empties `src/`, and `remove ../../x`, an absolute path or a hostile
registry name deletes that directory. Build a `ComponentName` type that is accepted only as `[a-z0-9_]+` at every entry
(argv, the registry manifest's `name`, the lock file's keys), and a containment check before any `remove_dir_all`: the
resolved target must be a strict child of the components root.

## Status / trigger

On main since PR #203 (the batch of 2026-11-27). `cli/src/name.rs` holds `ComponentName` (`[a-z0-9_]+`) and the guards
`remove_dir_within` / `remove_file_within`. Names are parsed at `Registry::find` (argv of `add`, `remove`, `update`, and
dependency lookups), at `Registry::read` (every installable component's manifest `name`; the registry root's own name, for
example `shadcn-dioxus`, is not a component name and is not checked), in `remove` for the whole list before the first
deletion, and in `Lock::load` (component keys). Every `remove_dir_all` and `remove_file` on a component path
(`add.rs` overwrite and `remove`, `update.rs` `--force` and file deletes) goes through the guard: a strict descendant of
the components root by spelling and by the real location of its parent. Proof: unit tests in `name.rs`, the binary
tests `cli/tests/hostile_names.rs` (`..`, `../../victim`, an absolute path, a hostile registry name with `--force`, a
lock key; each an error, nothing deleted) and the recorded reproduction commands run against a scratch project. The install smoke passed on the merged tree (2026-11-29, `scripts/registry-install-smoke.sh --cli`, 83/83 components; see row 530), and `cargo test` in `cli/` is 65 unit and 4 binary tests, green.

**Open, the one remainder (the owner's call):** `components_dir`, `--module-path` and `--global-assets-path` are the user's own roots and are not validated. The row stays open until the owner decides whether they belong here; if they do, the same guard applies to those three, if not, the row closes with that decision recorded.

## Size

S: one type, its three entry points and the guard in `remove` and the `--force` overwrite.

## Detail

- **Files:** `cli/src/add.rs` (`remove`, the overwrite branch at `:216`), `cli/src/manifest.rs` (`Component.name`),
  `cli/src/lock.rs` (the component keys); a new small module for the type is the lane's choice.
- **Reproduction (2026-11-19, built CLI, scratch projects, every run exits 0):** `shadcn-dioxus remove -- ..` empties
  `src/`; `remove ../../victim` and `remove <absolute path>` delete the sentinel directories; `add --path <registry>
  --force --skip-cargo-add ../..` against a local registry whose `component.json` name is `../../victim` deletes
  `victim/SENTINEL` and installs into `victim/`. All 84 `component.json` names of this registry already match
  `[a-z0-9_]+`.
- **Proof:** unit tests for `..`, `../../x`, an absolute path and a hostile registry name (each an error, nothing
  deleted); the reproduction commands above fail with an error and delete nothing; the install smoke
  (`scripts/registry-install-smoke.sh`) still passes for all 83 components.
- **Residue:** the evaluation's code-quality report also names `exclude`, `members` and `components_dir`
  (`cli/src/project.rs:76-78`) as unvalidated; that claim was not re-checked, so the lane reads them and the owner decides
  whether they belong here.
- Source: [`research/repo-evaluation-2026-11-19.md`](../research/repo-evaluation-2026-11-19.md), section 4.
