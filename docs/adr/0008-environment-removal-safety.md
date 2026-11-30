# ADR-0008: Removal protects unsaved work and treats linked environments together

## Status

Accepted.

## Context

Several environments can use one work folder: aliases
(`enw activate NAME=RECIPE`) and composed environments (ADR-0004) reuse what a
recipe cooked earlier. Before this decision, removal never looked at other
environments: it ran the cleanup for one environment's recipe and deleted that
environment's metadata folder. Removing one environment could therefore delete
a folder another one still used.

The Git cleanup relied on plain `git worktree remove`
(`enwiro-sdk/src/git.rs`). It refuses a worktree with modified or untracked
files, but not one with detached commits or a paused rebase, and it does not
protect uncommitted work in a worktree nested under an ignored path.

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

**Metadata folder files of an environment that is not `done`**

- ✓ **Chosen - `enw rm` deletes them after its usual confirmation, as today.**
  This is deletion the user asked for.
- ✗ **Rejected - refuse and list the files.** The extra layer belongs to
  automatic removal.
- ✗ **Rejected - list the files in the prompt and refuse with `-y`.** The same
  extra layer, for explicit removal.

**Real files in a composed environment's work folder**

- ✓ **Chosen - automatic removal keeps the environment; `enw rm` deletes them,
  as today.** `done` does not cover losing work in a work folder.
- ✗ **Rejected - both delete them, as today.** Work saved there is lost without
  the user asking for removal.

**Ignored files in a Git worktree**

- ✓ **Chosen - they are not unsaved work**, as in `git worktree remove` today.
- ✗ **Rejected - any ignored file is unsaved work.** Most worktrees hold ignored
  build output, so removal would often be blocked.
- ✗ **Rejected - ignored files count unless listed as disposable.** A list to
  maintain, and unknown names still block removal.

**Worktrees nested inside a removed Git worktree**

- ✓ **Chosen - not checked, as today.**
- ✗ **Rejected - keep the worktree if a nested worktree of the same repository
  has unsaved work.**
- ✗ **Rejected - also search for nested checkouts of other repositories.**
  Slower, and more code.

**Detached commits and an unfinished rebase in a Git worktree**

- ✓ **Chosen - they are unsaved work.** The cookbook keeps the worktree and says
  why.
- ✗ **Rejected - leave removal to `git worktree remove` alone.** It does not
  refuse detached commits, which then become unreachable.

**Automatic `done` for a worktree switched to another branch**

- ✓ **Chosen - still marked `done`, as today.** The user can give it another
  status, which a cookbook does not overwrite.
- ✗ **Rejected - not marked while on another branch.** The cookbook would have
  to guess the user's intent.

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

**Removing a linked group by hand**

- ✓ **Chosen - `enw rm` refuses until every member is named.** `-y` never
  removes an environment the user did not name.
- ✗ **Rejected - list the group and remove it after one confirmation.**

**A cleanup that keeps a resource partway through a linked group**

- ✓ **Chosen - stop and keep every member's metadata folder.** The user fixes
  the problem and runs the removal again.
- ✗ **Rejected - a check-only step in the cookbook contract**, asked of every
  member before anything is deleted. A new interface for every cookbook.

**What `evergreen` means for removal**

- ✓ **Chosen - it cannot be removed, protects what it records, and links
  nothing through it.** To remove it, the user first gives it another status.
- ✗ **Rejected - it keeps its whole linked group.** The group would never
  qualify for automatic removal.
- ✗ **Rejected - `enw rm` removes it when named, as today.** Needs its own rules
  for naming or leaving out an `evergreen` member.
- ✗ **Rejected - it stays but still connects others.** One active environment
  could keep every environment composed with the same `evergreen` part.
- ✗ **Rejected - one-way links, where it holds what it uses.** One `evergreen`
  composed environment would block every other combination of its parts.

## Decision

- Removal protects the user's work in the environment work folder. Each
  cookbook decides what counts as unsaved work there, as best it can. The core
  has no tool-specific logic for it.
- The Git cookbook does not look for worktrees nested inside the one it removes.
- No cookbook checks a composed environment's work folder, so enwiro does: a
  composed environment whose work folder holds anything other than links does
  not qualify for automatic removal. Explicit removal deletes it, as today.
- For the Git cookbook, ignored files are not unsaved work.
- For the Git cookbook, a detached `HEAD` with commits that no branch, tag or
  remote branch contains is unsaved work, and so is an unfinished rebase. The
  cookbook checks for them itself and reports them as the reason for keeping the
  worktree, which the cookbook interface already supports. Commits left behind by
  switching away from a detached `HEAD`, or held only by a ref private to the
  worktree, are not detected.
- Files the user or an agent saved in the environment metadata folder are user
  work. Automatic removal may delete them only from a `done` environment.
  Explicit removal may delete them whatever the status, as today.
- `done` means the same whoever set it. Work continued after marking an
  environment `done` is a user error, but the permission still does not cover
  unsaved work in the work folder.
- An issue or pull request environment is marked `done` from the state of the
  issue or pull request, whichever branch its worktree is on.
- Reusing a folder that was cooked earlier for the same recipe is fine. The
  environments that result are not independent.
- Two records name the same recipe only if both the cookbook and the recipe name
  match.
- Automatic removal takes only environments that qualify: both `done` and
  stale, as today.
- Automatic removal takes linked environments only when every environment
  connected to them, directly or through others, qualifies. With `foo`, `bar`
  and `foo+bar`, an active `bar` keeps all three.
- `enw rm` refuses to remove a linked environment on its own and lists the
  linked ones. The user removes the group by naming every member.
- `enw stale prune` removes a linked group when every member qualifies.
- An `evergreen` environment cannot be removed, by `enw rm` or by
  `enw stale prune`. After the user gives it another status, the normal rules
  apply to it. A status the user sets is not overwritten by a cookbook.
- Nothing an `evergreen` environment records is deleted: no cleanup is called
  for a recipe it records, or for a recipe whose cooked folder it records.
  When a group is removed, a line is printed for each cleanup skipped for this
  reason.
- An `evergreen` environment is never a member of a linked group, and sharing
  something it records does not link other environments. With `notes`
  `evergreen`, an active `bar` does not keep `foo` through `foo+notes` and
  `bar+notes`.
- If any cleanup in the group keeps its resource or fails, every member's
  metadata folder stays.
- Nothing is removed while any environment's metadata cannot be read, since it
  could be `evergreen` or linked. Such metadata is never overwritten.
- Automatic removal checks each linked group again right before removing it, and
  drops one that no longer qualifies.
- The whole linked group is what gets removed; no member is primary. The group
  need not be a tree. Cleanup runs once for each distinct recipe in the
  members' records that no `evergreen` environment protects, and metadata
  folders are deleted only after every cleanup succeeds.
- Cleanups run in a fixed order, such as alphabetical by recipe, and stop at the
  first one that keeps its resource or fails.
- A composed environment records each part's recipe and cooked folder when it
  is cooked. A symlink the user adds by hand does not link environments.

## Consequences

### Positive

- Removing one environment no longer breaks another that enwiro knows is
  related to it.
- Links need no stored state that can go stale, and nothing new from cookbooks.

### Negative / Trade-offs

- One environment that does not qualify for automatic removal, unless it is
  `evergreen`, keeps its whole linked group on disk.
- For `evergreen` the core decides to skip a cleanup, and a composed
  environment can disappear while one of its parts remains.
- Removing an environment can free no disk space, because an `evergreen`
  environment protects its folder.
- If another recipe uses a protected folder, its whole cleanup is skipped.
  Anything else it created can remain with no environment recording it.
- Removing an `evergreen` environment takes an extra step.
- Any real file in a composed environment's work folder, such as a tool's local
  settings, blocks its automatic removal.
- Changing an `evergreen` status changes which environments are linked.
- Composed environments cooked before this change get no special handling. They
  link to nothing and their parts are not cleaned up, because there are barely
  any of them.
- A wrong "kept" from a cookbook is resolved by hand.
- Removing a Git worktree deletes its ignored files, including local
  configuration the user may have wanted.
- If two recipes share a folder and their cleanups judge it differently, the
  first to run decides.
- Two different folders made for one recipe cannot be told apart by a cleanup
  call, so one can be left on disk.
- A linked group can be left partly cleaned. Until a retry succeeds, some
  members point to a folder that no longer exists.

### Risks

- A cookbook script can delete a folder that contains another environment's
  work folder, or a folder that no environment record points to.
- A worktree nested under an ignored path in a removed worktree is deleted with
  it, including uncommitted work. An environment pointing at it is left
  dangling.

## Implementation notes

- `enwiro/src/links.rs` derives linked groups and cleanups from the records;
  `remove_group` (`enwiro/src/commands/rm.rs`) removes one group for both
  commands.
- `unsaved_in_wrapper` (`enwiro/src/commands/stale.rs`) is the composed work
  folder check.
- `cook_composed_environment` (`enwiro/src/context.rs`) records each part in
  the `parts` field of `meta.json`. A daemon older than that field drops it when
  rewriting the file, so it must be restarted on upgrade.
- The Git checks are in `remove_worktree` (`enwiro-sdk/src/git.rs`), shared by
  the git and github cookbooks.

## Related decisions

- [ADR-0004](0004-recipe-grammar-and-composed-environments.md): composed
  environments share their parts' folders.
- [ADR-0007](0007-cookbook-prune-capability.md): a failed cleanup keeps the
  environment.
