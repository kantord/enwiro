---
title: Removing environments
description: How enwiro removes environments and their folders without losing work that is still in use.
---

```sh
enw rm <NAME>...
enw stale prune
```

`enw rm` removes the environments you name. `enw stale prune` removes the ones
that are both `done` and unused for a while (30 days unless you pass `--days`).
Mark an environment with [`enw mark`](/reference/cli/#enw-mark) if enwiro should
treat it differently.

Before an environment goes away, the cookbook it came from gets a chance to
clean up, for example by deleting a git worktree. A cookbook can refuse, for
example because the worktree has uncommitted changes. Enwiro then keeps the
environment, prints the reason, and you can run the removal again once you have
dealt with it.

Two kinds of files can be deleted:

- Anything in the environment's metadata folder under `~/.enwiro_envs`, such as
  notes you saved there.
- Whatever the cookbook cleans up. For a
  [git worktree](/cookbooks/available-cookbooks/git/#removing-a-branch-environment)
  that is the folder you worked in, including its ignored files.

Enwiro removes nothing if it cannot read the metadata of any environment. The
error names the file to fix or delete.

After upgrading enwiro, restart `enwiro-daemon`. An older daemon that is still
running forgets the parts of composed environments.

## Linked environments

Environments are linked when they were cooked from the same recipe or use the
same folder. A composed environment such as `foo+bar` is also linked to every
environment that uses `foo` or `bar`. Linked environments are removed together:

- `enw rm` refuses to remove only some of them and prints the command that
  removes all of them.
- `enw stale prune` removes them only when every one of them is `done` and
  unused.
- If one cleanup refuses or fails, all of them are kept.

Removing a composed environment cleans up its parts. Composed environments
created with an older version of enwiro did not record their parts, so these are
left on disk.

`enw stale prune` never removes a composed environment whose folder holds files
or folders of its own, besides the links to its parts. `enw rm` does, and
deletes them.

## Evergreen environments

An `evergreen` environment cannot be removed. Nothing it uses is cleaned up,
and sharing something with it does not link other environments. Removing another
environment that uses the same recipe or folder says what was left in place:

```
✓ foo
  kept foo: used by evergreen env foo+bar
```

To remove an `evergreen` environment, give it another status first:

```sh
enw --env <NAME> mark ready
```
