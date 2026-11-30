# Enwiro

Enwiro manages project environments: it materializes them from recipes and
launches applications inside them, integrated with the user's window manager
or multiplexer through adapters.

## Language

**Environment**:
A named place to do one piece of work, in which applications can be launched.
It pairs a metadata folder with a work folder. Its name is derived from the
workspace name.
_Avoid_: enw (colloquial), workspace (that is the WM-side concept)

**Environment metadata folder**:
The folder belonging to one environment that holds what is recorded about it.
_Avoid_: environment folder

**Environment work folder**:
The folder holding the user's work and data, where an environment's
applications launch. It is what removal safety protects.
_Avoid_: main folder, target folder

**Explicit removal**:
Removal of environments the user names. Asking for it is the permission.

**Automatic removal**:
Removal of environments that enwiro selects. It needs the extra permission of
each being both done and stale.
_Avoid_: pruning (also names a cookbook's cleanup)

**Done**:
A status saying that an environment's work is finished, and a soft permission
to remove it. It is not enough for automatic removal on its own. It means the
same whether the user or a cookbook set it. The permission covers user files in
the environment metadata folder. It does not cover losing unsaved work in the
environment work folder.

**Unsaved work**:
Work that removing an environment would destroy for good. What counts depends
on the cookbook, and detecting it is not always reliable.

**Stale**:
Not used by the user for a long time.
_Avoid_: old (reads as age since creation)

**Linked environments**:
Environments that enwiro's own records connect: the same recipe, the same work
folder, or one composed from another's recipe or work folder. What lies inside
a work folder never links them. They are not independent: explicit removal must
name all of them, and automatic removal needs all of them to qualify. An
evergreen environment, and anything it records, links nothing.

**Evergreen**:
A status for an environment that is never finished. The environment cannot be
removed while it has this status, nothing it records is deleted, and it keeps no
other environment from being removed.

**Workspace**:
The window-manager or multiplexer container (i3 workspace, tmux session)
that an environment is presented in. Managed through the adapter.
_Avoid_: environment

**Recipe**:
A description of how to produce a work folder, offered by a cookbook.

**Description** (`meta.json` field):
The one-line label meant to convey an environment's goal in adapter UIs
(e.g. tauler's workspace list). Resolved once, at cook time, and frozen
into `meta.json` thereafter - it is not the same thing as `Goal`.
_Avoid_: goal (colloquial for this in bug reports; the structured field is
a different, separate thing - see `Goal`)

**Goal** (`GoalDetail`):
A structured `{kind, label, detail}` field describing why an environment
exists (e.g. `{kind: "github_issue", label: "Fix auth bug", detail:
{repo, number}}`). Exists in `meta.json` and on cookbook-declared recipes.
Not currently rendered by any adapter UI - `Description` is what's shown
today, and is a strictly weaker stand-in for the same idea.

**Cookbook**:
A plugin that lists recipes and can cook them.

**Cooking**:
Producing a work folder from a recipe, done by a cookbook. Enwiro then creates
an environment around one or more cooked folders. Synchronous work owned by
activation; a cook is either finished or not, there is no observable
in-progress state.
_Avoid_: provisioning, preparing (UI copy may say "preparing")

**Activation**:
Switching to (creating if needed) the workspace for an environment and
creating the environment, which cooks its recipes, if it does not exist yet.
The sole owner of cooking in interactive flows.

**Adapter**:
The integration that talks to the window manager or multiplexer: it resolves
the current workspace's environment name and activates workspaces.

**Wrapping**:
Launching a command inside an environment (its directory and identity
applied to the process). Degrades to a bare launch when no environment can
be resolved.

**Shell launch** (`enw shell`):
Wrapping the user's shell in the current environment, waiting for a pending
cook to finish before starting it. Falls back to a plain, unwrapped shell
when no environment exists or nothing enwiro-related is reachable.

**Project**:
A named, configurable codebase-identity that environments resolve to. It is
the home of per-codebase policy (isolation first, other rules later), carried
by the project-level `.enwiro.toml`. Distinct from an environment, which is
per-workspace; the same project can be present as many environments (branches,
worktrees).
_Avoid_: policy scope (same thing, coined before "project" was settled)

**Isolation**:
A project policy deciding how an environment's applications are wrapped when
launched: run on the host, inside a container, or inside a microVM. Owned by
the wrap layer, not the recipe or cookbook.
_Avoid_: sandboxing (conflates with the loop layer; enwiro only owns the
isolation substrate, not the agentic loop that runs on it)
