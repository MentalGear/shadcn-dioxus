---
id: 530
title: "`add` installs transactionally: stage, move into place, edit Cargo.toml and mod.rs last, save the lock on every exit"
status: "LANDED in PR #203 (the batch of 2026-11-27) On main since PR #203 (the batch of 2026-11-27), on top…"
size: "M: the install pipeline in add.rs, a…"
area: tooling
updated: 2026-11-29
---

# Row 530: `add` installs transactionally

## Item

`add` changes the project in this order: `ensure_components_module` writes `mod.rs`, then `cargo add` edits `Cargo.toml`
(`cli/src/add.rs:397`), then for each component it copies the files, copies the global assets and edits `mod.rs`, and
`lock.save` runs last (`add.rs:447`). A failure in component N leaves `Cargo.toml` edited, the earlier components copied
and declared, component N copied and not declared, and no lock entry. With `--force`, `remove_dir_all(dest)` runs before the
copy (`add.rs:216`), so a failed copy loses the old directory and the user's edits to it.

Build the order the other way: stage every component into a temporary directory, move each into place only when all of
them staged, edit `Cargo.toml` and `mod.rs` last, and save the lock on every exit path (the error path included, for what
was moved). `--force` keeps the old directory until the new one is in place (rename the old aside, move the new in, delete
the old).

## Status / trigger

LANDED in PR #203 (the batch of 2026-11-27) On main since PR #203 (the batch of 2026-11-27), on top of row 529. `add` stages every component into
`<components root>/.shadcn-dioxus-staging` and reads and decides every global asset (`plan_global_assets`) before the
project changes; the staging area sits under the components root so each rename stays on one filesystem (a rename across
filesystems, which `std::env::temp_dir` may be, is a copy and not atomic). Then each staged component moves into place
(`--force` renames the old directory aside into the staging area and renames it back if the new one cannot move in), the
assets are written, and `mod.rs` and `cargo add` run last. The lock is saved on every exit path when it changed, so an
error after some components moved records those. The staging area is deleted on every exit (a `Drop` guard), taking the
replaced old directories with it, and a components directory this run created is removed again if it is still empty.
`add` is 55 lines (was 134); the longest new function is `install`, 65.

Proof: `add::tests` fail component N's copy (a dangling symlink; a missing global asset) and assert the whole project
tree (Cargo.toml, `mod.rs`, components, assets, lock) is byte-identical, in an existing and in a new project; a `--force`
test whose copy fails leaves the old directory with its edits; a `--force` success replaces the directory, leaves no
staging area and records the new files in the lock.

The install smoke passed on the merged tree (2026-11-29): `scripts/registry-install-smoke.sh --cli <the built shadcn-dioxus>` installed 83/83 components and `cargo check` of the app was green; `cargo test` in `cli/` is 65 unit and 4 binary tests, all green. The residue under "Detail" is a property of the design (what a crash between two renames or a failing `cargo add` leaves), not work the row still owns.

## Size

M: the install pipeline in `add.rs`, a failure-injection test, the install smoke.

## Detail

- **Files:** `cli/src/add.rs` (`add`, `copy_dir`, `copy_global_assets`, the overwrite branch), `cli/src/lock.rs` (save on
  every exit), `cli/src/project.rs` if the staging path needs the crate root.
- **Proof:** a test that fails component N's asset copy (an unreadable file or a read-only target) and asserts that
  `Cargo.toml`, `mod.rs`, the lock and every pre-existing component directory are byte-identical to before; a `--force`
  test whose copy fails and leaves the old directory intact; `scripts/registry-install-smoke.sh` passes for all 83.
- **Residue:** `cargo add` runs after `mod.rs` is declared, so a `cargo add` failure leaves the components installed and
  declared (the error says so). A crash between two renames can still leave one component half-moved; the lock records only what was moved.
- Source: [`research/repo-evaluation-2026-11-19.md`](../../research/repo-evaluation-2026-11-19.md), section 4.
