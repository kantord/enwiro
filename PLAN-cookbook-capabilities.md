# Plan: `prune` cookbook capability (and optional `gear`)

Status: draft, not implemented. Do not commit this file.
Base: start from `origin/main`. It already contains `bb7486c` as `8ac4328`
(#946).
Implements: #328, for `prune` (and `gear` with optional commit 4).

Breaking changes are fine: the author is the only active user.

## Problem

This plan covers cleanups that **report a failure**. Several paths report
success while leaving the worktree behind; see "Not covered".

1. `enw rm` and `enw stale prune` delete an env even when its cookbook's
   cleanup failed (daemon down, timeout, crash). The env held the only record
   of how to retry. Reproduced in a sandbox: daemon down leaves the worktree
   orphaned.
2. The delete-anyway behavior exists because obsidian and chezmoi have no
   `prune`. The host calls it anyway, it fails every time, and keeping the env
   on failure would leave those envs stuck.
3. (Optional commit 4) A crashing `gear` is silent: the client turns every
   failure into `Ok(None)` (`enwiro-sdk/src/client.rs`).

## Design rule

As in #328: **a capability means "this cookbook implements the subcommand"**.
The host calls it only if declared, so any failure is a real failure.

| `prune` | Host behavior |
|---|---|
| Not declared | Do not call it. Delete the env (`✓`) |
| Declared, succeeds | As today |
| Declared, fails | Keep the env (`✗`) |
| Metadata probe fails or takes over 5s | Unknown, so keep the env (`✗`) |

The last row makes `metadata` **required** for cookbooks. Without it, a broken
or slow binary would count as "declares nothing" and the env would be deleted
silently. All four in-repo cookbooks already implement it.

| Cookbook | Declares | Code change |
|---|---|---|
| git | `listen`, `prune` | declaration |
| github | `listen`, `prune` (+ `gear`) | declaration, stop hiding discovery errors, prune old-format worktrees |
| obsidian | `listen` (+ `gear`) | none for `prune` |
| chezmoi | `listen` | none |

git declares `prune` for all its recipes, so a base-repo env (no `@`, nothing
to leave behind) is also kept while the daemon is down. Accepted.

## Steps

Commits 1, 2, 3 and 5, plus an optional commit 4. Each is test-first (write the test, see
it fail, change the code) and leaves the workspace green.

**Run every test with `ENWIRO_RPC_SOCKET=/nonexistent`.** Existing `enwiro`
tests send `env.mark` requests to whatever daemon is configured, with env names
such as `foo` and `my-env`.

### Commit 1: `fix: report cookbook prune failures on one readable line`

Today the message is a duplicated `ErrorObject { .. RawValue(..) }` dump.
After commit 3 users act on it, so fix it first.

- `enwiro-sdk/src/client.rs`, `RpcCookbookClient::prune`: for a JSON-RPC call
  error, build the message from the error object's `message` plus the
  `stderr` field of its `data`, joined with `": "`, with all whitespace runs
  collapsed to one space. Other errors (daemon unreachable) keep their context
  chain, also collapsed.
- `CookbookClient::prune`: collapse stderr the same way.
- Collapse the invalid-output error from `PruneOutcome::parse_stdout` too; it
  embeds raw stdout.
- Do not change `invoke` error rendering for `cook`.
- Test the formatting as a pure function: call error with stderr, call error
  without data (timeout), connection error. Assert one line and no `RawValue`.

### Commit 2: `fix: give cookbook prune its own time limit`

`prune` shares the 10s cap meant for best-effort reads. Once a failure keeps
the env, a large worktree would fail the first run while `git` is still
deleting, and slow repo discovery would make envs fail on every run.

- `enwiro-sdk/src/client.rs`: add `PRUNE_TIMEOUT` (55 seconds);
  `CookbookClient::prune` uses it.
- `enwiro-daemon/src/rpc.rs`, `best_effort_op_timeout`: rename to
  `op_timeout`; `gear` and `external-paths` stay at 10s, `prune` uses
  `PRUNE_TIMEOUT`.
- No client change. `connect_at` inherits jsonrpsee's 60s request timeout;
  55s stays under it, so the daemon's own timeout message wins. Say so in the
  doc comment of `PRUNE_TIMEOUT`: raising it past 60s also needs a client
  change.
- Why 55s: no real cleanup durations have been measured. Raise it if real
  cleanups hit the limit.
- Tests: the timeout chosen per operation (the existing tests in `rpc.rs` only
  assert `is_some`), and `prune` stays under 60s.
- Docs: replace "gives it 10 seconds" in `docs/creating-a-cookbook.md`.
- Cost: a hanging `prune` blocks for up to 55 seconds, per env in
  `stale prune`. Ctrl-C on `enw` does not stop the running prune, so a rerun
  can overlap it (overlap not tested).

### Commit 3: `feat!: call prune only on cookbooks that declare it, keep the env if it fails`

One commit: the gate without the git and github declarations would skip every
cleanup.

SDK:
- `enwiro-sdk/src/cookbook.rs`: add `CookbookCapability::Prune`, wire name
  `prune`, include it in `ALL`.
- `enwiro-sdk/src/metadata.rs`: expose a probe that returns the error, next to
  the existing best-effort `fetch_metadata`.
- `enwiro-sdk/src/client.rs`: both cookbook clients keep the probe error.
  Other uses of metadata (priority, `project_overridable`) still fall back to
  defaults.
- `RpcCookbookClient` also keeps the config error. Today
  `resolve_config_with_walker` warns and sends `{}` when the config cannot be
  loaded. git then finds no repo, prints nothing and exits 0, so the env is
  deleted with `✓` and the worktree stays (reproduced in review with a TOML
  syntax error). Store it with whitespace collapsed (commit 1 helper), because
  TOML errors span several lines.
- `prune` in `RpcCookbookClient`, in this order: probe failed: `Err`;
  `prune` not declared: `Ok(None)` without calling; config error: `Err`;
  otherwise call. `CookbookClient::prune` does the first two steps and calls.
- Update the `prune` doc comment on the trait.

Daemon:
- `enwiro-daemon/src/lib.rs`, `cookbook_sources`: add a do-nothing match arm
  for `Prune`. Change the "no recognized capabilities, not spawning listen"
  log to test for `Listen` specifically.

CLI:
- `enwiro/src/commands/rm.rs`, `remove_env`: an `Err` from
  `prune_cookbook_resource` returns early:

```rust
Err(err) => {
    return Ok(RemoveOutcome::Kept {
        reason: format!(
            "cleanup failed: {err:#} - fix it and run again, or delete \
             {} to drop the env (its resources stay on disk)",
            env_path.display()
        ),
    });
}
```

- Delete the TODO, `RemoveOutcome::CleanupFailed`, its `!` output line,
  `PruneTally::warnings` and "warnings N" in the `stale prune` summary.
  Nothing can produce them any more.

Cookbooks:
- git and github `main.rs`: add `CookbookCapability::Prune` to `metadata`.
- github `prune_recipe`: propagate errors from `discover_github_repos` instead
  of turning them into `Ok(None)` (`resolve_repo_config(..)` is wrapped in
  `let Ok .. else` today). An unknown or ambiguous repo name (`resolve_in`
  fails) still means `Ok(None)`. Take the discovery result as an argument in an
  inner function so a test can pass an error.
- github `prune_worktree`: also check the old-format PR worktree path that
  `cook` still returns. Today such an env is deleted with `✓` and the worktree
  stays. Put the path in one helper shared with `cook`.

Tests:
- `rm.rs`: replace
  `removes_the_env_but_reports_it_when_the_cookbook_prune_fails` with: a
  failing prune keeps the env and `meta.json`; the reason contains the error
  and the env path. Update the report and `needs_attention` tests, and the
  comment in `skips_pruning_for_an_env_with_no_recorded_cookbook`.
- `stale.rs`: a failed prune is counted under `kept`, exit is non-zero. Update
  the two tests that assert "warnings 0".
- `enwiro-sdk/tests/`, on **both** clients, with fixture binaries: undeclared
  and a failing `prune` gives `Ok(None)`; failing `metadata` gives `Err`.
- `RpcCookbookClient::new` calls a private constructor that takes the probe and
  config results. Test that constructor, so dropping an error fails a test:
  declared + multi-line config error makes `prune` return a one-line `Err`.
- Every `RpcCookbookClient::prune` test uses a cookbook name that cannot be
  installed (`enwiro-test-absent`): in the red step, or after a regression,
  the call goes on to the daemon and could remove a real worktree.
- git and github: metadata declares `prune` (move the `CookbookMetadata`
  literal into a `fn metadata()` so a unit test can reach it).
- github: discovery error is `Err`; old-format worktree is pruned.

Docs:
- `docs/creating-a-cookbook.md`: `metadata` is required; list `prune`; replace
  "The only cookbook capability today is `listen`"; `prune` runs only if
  declared, and then a non-zero exit, a timeout or bad output keeps the env.
  Update the "Metadata is optional until you need `listen`" tip.
- New ADR `docs/adr/0007-cookbook-capabilities.md` and an index row
  (`docs/adr/README.md` asks for one when the cookbook protocol changes).

### Commit 4 (optional, see decision 1): `feat!: call gear only on cookbooks that declare it, report failures`

- Add `CookbookCapability::Gear` (wire name `gear`) and its daemon match arm.
- Both clients' `gear`: probe failed: `Err`; not declared: `Ok(None)` without
  calling; declared: `Err` for spawn failure, timeout, non-zero exit and
  invalid JSON. Empty stdout with exit 0 means "no gear": `Ok(None)`. Errors
  use the commit 1 formatter. The direct client gets `Result<Output>`, where a
  non-zero exit is `Ok`, so check the status there.
- `enwiro/src/context.rs`, `write_gear_if_present`: call
  `self.notifier.notify_error` with the cookbook name and the full error chain
  (`{:#}`). A `warn` on stderr is not enough: launcher activations have no
  terminal, and kanban cooks while its screen is active. Cooking still
  succeeds.
- github and obsidian declare `gear`, in this same commit.
- github `gear_with_writer`: also check the old-format path (commit 3 helper),
  otherwise every cook of such an env reports a failure.
- obsidian `gear`: read the stdin payload, so the daemon's payload write cannot
  hit a closed pipe.
- Tests: declared + non-zero is `Err` whose text contains the stderr; declared
  + empty stdout is `Ok(None)`; undeclared is not called. Update the tests in
  `enwiro-sdk/tests/gear_integration.rs` that expect gear from `{}` metadata or
  a missing binary. Assert the notification with the existing
  `NotificationLog`.
- Docs: add a `gear` section to `docs/creating-a-cookbook.md` (output format,
  empty stdout, non-zero exit) and list the capability.

### Commit 5: `feat: show a spinner while cleaning up an env`

- `enwiro/src/commands/rm.rs`: while `prune` runs, show
  `⠋ cleaning up '<name>'... (12s)` on stderr, then clear the line before the
  outcome is written. Both `enw rm` and `enw stale prune` go through
  `remove_env`.
- Only when stderr is a terminal. Otherwise print nothing extra.
- Only for envs whose cleanup actually calls a cookbook; no flash for envs
  that skip it.
- Share the frames and line clearing with `enwiro/src/commands/shell.rs`
  instead of copying them. The blocking `prune` call stays on the main thread;
  the spinner runs on its own thread and must stop on success and on error.
- Test the line text as a pure function. Check the terminal behavior by hand in
  the sandbox.
- No cookbook protocol or daemon change. It cannot tell a hung cleanup from a
  slow one; the 55s limit handles that.

## Upgrading your machine

Install the cookbooks first, then `enwiro` and the daemon, then restart the
daemon.

- A new `enw` with an old git or github cookbook skips cleanup and shows `✓`.
- An old daemon still cuts `prune` at 10s.

## Risks

An env stays until its declared `prune` succeeds.

| Cause | How the user gets out |
|---|---|
| Daemon down | Start it, run again |
| Cleanup over 55 seconds | `git` keeps running after the cookbook is killed. Run again **after it has exited**; an earlier rerun can time out again, or may report uncommitted changes on the half-deleted tree (that last part is untested) |
| Cookbook fails the metadata probe | Fix the binary, run again |
| Broken user-level cookbook config | Fix the config, run again |
| `cookbook-git.toml` or its `repo_globs` missing (keeps every github env) | Restore it; the error names the git cookbook configuration |
| A bad glob, or a repo whose name cannot be derived (blocks every `repo@branch` env; a bad glob also blocks every github env) | Fix the glob, or exclude that repo |
| Cause that cannot be fixed | Delete the env directory named in the message |

## Verification

1. `cargo fmt --all --check`
2. `cargo clippy --workspace -- -D warnings`
3. `ENWIRO_RPC_SOCKET=/nonexistent cargo test --workspace`
4. `cargo clippy -p enwiro-daemon --all-targets --features container-wrap -- -D warnings`
   and `ENWIRO_RPC_SOCKET=/nonexistent cargo test -p enwiro-daemon --features
   container-wrap` (both run in CI)
5. Isolated sandbox (own `HOME` and runtime dir; never the live daemon, envs or
   window manager):
   - daemon down: git env kept `✗`, worktree intact; start daemon, rerun: `✓`
   - git taking 30s (past the old 10s limit): `✓`
   - git taking over 55s: `✗` with the daemon's timeout message; a run after
     `git` exits: `✓`
   - broken `cookbook-git.toml` and broken `cookbook-github.toml`: env kept `✗`
   - obsidian and chezmoi env, daemon up and down: `✓`
   - undeclared cookbook: `✓`, `prune` not called
   - cookbook whose `metadata` fails: `✗`
   - if commit 4: declared `gear` that exits 1 notifies, cook still succeeds

## Decisions for the user

| # | Question | Recommendation |
|---|---|---|
| 1 | Include `gear` (commit 4)? | Skip for now: #328 says "No urgency" for it, and it does not affect data safety |
| 2 | Prune time limit? | Decided: 55 seconds |
| 3 | Make `metadata` required? | Yes (the plan assumes it) |
| 4 | Add `enw rm --force` for stuck envs? | Not now; the message names the directory to delete |
| 5 | Fix the silent `✓` paths under "Not covered" next? | Yes, separately; start with composed envs |
| 6 | Capabilities for `external-paths` and `describe`? | Not in this plan |
| 7 | #328 afterwards? | Close it if commit 4 ships, otherwise keep it open for `gear` |
| 8 | Fix the tests that reach the live daemon? | Yes, as a separate issue |

## Not covered

These report success today and still will: the env is deleted with `✓` and the
worktree stays.

- Composed envs: cookbook `composed` matches no plugin, so no part is pruned.
- Cookbook binary not on the CLI's `PATH`.
- git: bare repo in `repo_globs`; repo moved, unmounted or unopenable; two
  repos with the same directory name; changed `worktree_dir`.
- A missing user config file, or a dangling symlink to it, loads as empty:
  for `cookbook-git.toml` git envs report `✓` (github envs are kept after
  commit 3); for `cookbook-github.toml` a custom `worktree_dir` is lost.
- A project `.enwiro.toml` that overrides `repo_globs` for the directory `enw`
  runs in, or a malformed one (skipped silently).
- github: a repo no longer matched by `repo_globs`, or a repo name that became
  ambiguous after cooking.

Also not covered:

- Half-removed worktrees that stay stuck.
- Ignored files deleted without warning.
- #943 (record the commit hash at `mark done`).
