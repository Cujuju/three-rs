# three-rs

This describes the maintainer's bare-repo worktree layout. A plain `git clone` works and needs none of it.

Bare-repo worktree layout. `.bare/` is the repository; `main/` is always checked out on `main`; every other branch is a sibling directory named exactly after it: `three-rs/<branch>/`.

Never `git switch`, `git checkout` or commit in `main/`. It is the clean copy to read and diff against.

Start a branch from `three-rs/`, not from inside a worktree: `git worktree add <branch> -b <branch> main`.

When a branch is done, settle its T3 thread; that removes the worktree. Otherwise, on Windows run `pwsh -NoProfile -File ~/.claude/skills/cujuju/worktree/finish.ps1 -Mode Remove -Target <path>` from outside it, never `git worktree remove`. On other platforms use `git worktree remove <branch>` from `three-rs/`. The branch itself stays.

Sessions start inside a worktree (`main/` or `<branch>/`), never in `three-rs/` itself.

## Verify

Run `node ~/.claude/skills/cujuju/verify/cli.mjs` from the worktree root before committing. Do not run `cargo test --workspace` yourself: the command queues with other projects and `verify.config.mjs` picks the checks. `--explain` lists them without running.

- It compares the branch to `origin/main`. Formatting always runs. Rust changes add clippy.
- Changed tests, examples and their shared modules run only the test targets that compile them, so the GPU tests and the e2e grader run only when affected.
- A change to a crate's library runs that crate and every crate that depends on it. `src/` is the root of all of them, so it runs everything (about 25 minutes, mostly the e2e grader).
- Fixtures, scripts, manifests, `Cargo.lock` and deleted files run everything, because their readers cannot be traced.
- Once a commit has passed, check later work with `--base <that commit>`, so a follow-up test or docs commit does not repeat the full run its branch needed. After a rebase, run without `--base` again.
- `--full` runs everything. Use it before a release (`docs/RELEASING.md`). Nothing runs it automatically.
- If cargo rejects the default toolchain as older than `rust-version`, set `RUSTUP_TOOLCHAIN` to a newer installed one. The e2e grader needs `THREE_JS_DIR` (see `CONTRIBUTING.md`).

## Build output

Build in the worktree's own `target/`. Never set `CARGO_TARGET_DIR`, and never put a target dir under the session scratchpad. A scratchpad target outlives its worktree, is invisible to anyone sizing the project, and a debug build here runs to tens of gigabytes; separate per-worktree scratchpad targets filled the disk on 2026-10-04. The in-repo `target/` is removed with the worktree, and sccache (the global `rustc-wrapper`) keeps a fresh worktree's first build cheap.

To recreate the layout on a fresh machine: `git clone --bare <url> .bare && echo 'gitdir: ./.bare' > .git && git worktree add main main`.

