# ADR-0008: Removal protects unsaved work and treats linked environments together

## Status

Proposed. The discussion is not finished: see [Open questions](#open-questions).

## Context

Several environments can use one work folder: aliases
(`enw activate NAME=RECIPE`) and combined environments (ADR-0004) reuse what a
recipe cooked earlier. `remove_env` (`enwiro/src/commands/rm.rs`) never looks at
other environments: it runs the cleanup for one environment's recipe and
deletes that environment's metadata folder. Removing one environment can
therefore delete a folder another one still uses.

The Git cleanup relies on plain `git worktree remove`
(`enwiro-sdk/src/git.rs`). It refuses a worktree with modified or untracked
files, but does not protect uncommitted work in a worktree nested under an
ignored path.

The terms used here are defined in [`CONTEXT.md`](../../CONTEXT.md).

## Decision drivers

- Safety ranks above convenience, but must not make removal unusable.
- Detecting unsaved work is not always reliable (squash merges, for example),
  and how to detect it is specific to each tool.
- The core stays tool-agnostic, and cleanup belongs to cookbooks.
- Cookbooks can be a user's own scripts, so the core cannot control what they
  do. It can manage what its own records say about environments.

## Considered options

**What `done` permits**

- ✓ **Chosen - a soft permission.** Together with staleness it makes an
  environment removable. It never covers unsaved work in the work folder.
- ✗ **Rejected - permission to discard everything.** Loses work.
- ✗ **Rejected - treating an automatic `done` differently from the user's.**
  `done` has one meaning.

**Resolving a cleanup that keeps a resource wrongly**

- ✓ **Chosen - manual cleanup, as today.**
- ✗ **Rejected - a discard flag on `enw rm`.** Overcomplicated.
- ✗ **Rejected for now - passing done status or last use to cleanup.** A
  cookbook can already run its own checks without them.

**What links environments**

- ✓ **Chosen - enwiro's own records.** Same recipe, same work folder, or one
  environment composed from another's recipe or work folder.
- ✗ **Rejected - inspecting what a work folder contains.** A symlink or folder
  inside it is content, not a relationship between environments.
- ✗ **Rejected - detecting folders nested inside one another.** The core cannot
  tell whether a cleanup would delete the outer folder.

**How links are marked**

- ✓ **Chosen - derived from each environment's own record.**
- ✗ **Rejected - each environment stores the names of those linked to it.**
  Every create or remove would have to update others.

## Decision

- Removal protects the user's work in the environment work folder. Each
  cookbook decides what counts as unsaved work there, as best it can. The core
  has no tool-specific logic for it.
- The Git cookbook should also keep a worktree when a worktree nested inside it
  has unsaved work.
- Files the user or an agent saved in the environment metadata folder are user
  work. A `done` environment permits deleting them.
- `done` means the same whoever set it. Work continued after marking an
  environment `done` is a user error, but the permission still does not cover
  unsaved work in the work folder.
- Reusing a folder that was cooked earlier for the same recipe is fine. The
  environments that result are not independent.
- Linked environments are removable only when every environment connected to
  them, directly or through others, is removable. With `foo`, `bar` and
  `foo+bar`, an active `bar` keeps all three.
- A combined environment records each part's recipe and cooked folder when it
  is cooked. A symlink the user adds by hand does not link environments.

## Consequences

### Positive

- Removing one environment no longer breaks another that enwiro knows is
  related to it.
- Links need no stored state that can go stale, and nothing new from cookbooks.

### Negative / Trade-offs

- One environment that is not removable keeps its whole linked group on disk.
- Combined environments cooked before this change have no recorded part
  folders, so only their recipes link them.
- A wrong "kept" from a cookbook is resolved by hand.

### Risks

- A cookbook script can delete a folder that contains another environment's
  work folder, or a folder that no environment record points to.
- A Git worktree with no unsaved work that is nested in a removed worktree is
  deleted, and an environment pointing at it is left dangling.

## Open questions

- Removing a linked group with `enw rm`: refuse until every member is named, or
  list the group and remove it after one confirmation?
- Files in the metadata folder of an environment that is not `done`. The
  proposal is to keep the environment and list them. Not confirmed.
- What the Git cookbook counts as unsaved work, for example ignored files,
  detached commits or an unfinished rebase.
- Whether an issue or pull request worktree switched to another branch should
  be marked `done` automatically.
- Whether "cooking" means producing a work folder or an environment.
  `CONTEXT.md` says environment; the cookbook `cook` command returns a folder.

## Implementation notes

Nothing here is implemented yet.

- `cook_composed_environment` (`enwiro/src/context.rs`) does not record part
  folders cleanly: they appear only among the paths written for isolation.
- Removal of a combined environment currently runs no cleanup for its parts.

## Related decisions

- [ADR-0004](0004-recipe-grammar-and-composed-environments.md): combined
  environments share their parts' folders.
- [ADR-0007](0007-cookbook-prune-capability.md): a failed cleanup keeps the
  environment.
