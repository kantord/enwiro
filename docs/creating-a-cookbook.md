# Creating an Enwiro Cookbook

A cookbook is a standalone program that tells enwiro how to discover and set up
project environments. You can write one in any language - Python, Bash, Go,
Rust, JavaScript, etc. Enwiro communicates with cookbooks by running them as
subprocesses and reading their stdout.

## How Enwiro Finds Your Cookbook

Enwiro scans every directory in `$PATH` for executables whose name starts with
`enwiro-cookbook-`. The part after that prefix becomes the cookbook name.

| Binary name                  | Cookbook name |
|------------------------------|-------------|
| `enwiro-cookbook-docker`      | `docker`    |
| `enwiro-cookbook-npm`         | `npm`       |
| `enwiro-cookbook-my-tool`     | `my-tool`   |

The binary must have executable permissions. Non-executable files are silently
ignored.

**Tip:** During development, place your binary in `~/.local/bin/` (or anywhere
on `$PATH`). Enwiro also checks the directory containing its own executable, so
co-locating your cookbook binary there works too.

## Subcommands

Your cookbook binary must handle three subcommands passed as the first argument:
[`list-recipes`](#list-recipes), [`cook`](#cook-recipe_name) and
[`metadata`](#metadata). [`prune`](#prune-recipe_name) and [`listen`](#listen)
are optional, and enwiro runs them only if `metadata` declares them.

### `list-recipes`

```
enwiro-cookbook-yourname list-recipes
```

Print available recipes to stdout as **JSON lines** (one JSON object per line).
Each object must have a `name` field and may optionally include `description`
and `sort_order`:

```json
{"name":"my-project","sort_order":0}
{"name":"another-project","description":"A short description","sort_order":50}
```

- Each line must be a valid JSON object with at least a `"name"` field.
- The `"description"` field is optional. Omit it or set it to `null` if there
  is no description.
- The `"sort_order"` field is optional (defaults to 0). It is a number from 0
  to 100 that controls how this recipe ranks globally against recipes from other
  cookbooks. Lower values appear first. See **Global sort order** below.
- The `"equivalent_to"` field is optional (a list of names; omit it when empty).
  It declares other recipe/environment names that would cook the *same*
  environment as this recipe. enwiro uses it to hide redundant recipes once one
  has been cooked. See **Equivalent recipes** below.
- Recipe names must stick to the recipe-name alphabet: letters and digits
  (any script), plus `@` `#` `/` `.` `_` `-`. See **Recipe names** below.
- Unknown fields are ignored, so you can add extra fields for your own use.
- Exit with code 0 on success.

**Ordering within your cookbook:** a good default is to list the most relevant
or most recently used items first. How that ranking is then combined with other
cookbooks' recipes is what `sort_order` controls - see below.

#### Recipe names

Recipe names share one global namespace with a fixed alphabet: letters and
digits (any script), plus the six special characters `@` `#` `/` `.` `_` `-`.
The daemon drops any recipe whose name steps outside it (with a warning in
its log), and a pattern claim never matches such a name.

Every other character is reserved for the recipe *grammar* - the expression
language users type. `+` already composes environments (`foo+bar` cooks both
recipes into one environment), and `(` `)` `,` `=` are reserved for planned
syntax. The reservation is what keeps the grammar extensible: a cookbook
that emitted `fix+v2` would otherwise collide with composition.

The allowed specials carry blessed meanings - conventions, not grammar, but
following them keeps names predictable across cookbooks:

| Character | Meaning                        | Examples                        |
| --------- | ------------------------------ | ------------------------------- |
| `#`       | an item within a container    | `enwiro#42`, `obsidian#my-note` |
| `@`       | a ref or variant of something | `my-project@some-branch`        |
| `/`       | hierarchy                     | `owner/repo`                    |

If your source data can contain other characters (spaces, `+`, emoji in a
note title...), normalize them into the alphabet yourself - e.g. slugify -
or those recipes will be dropped.

#### Global sort order

The `sort_order` field (0-100) lets enwiro merge recipes from different
cookbooks into a single relevance-ranked list. Without it, all recipes from a
higher-priority cookbook would appear before any recipe from a lower-priority
one, regardless of individual relevance. Ties within the same `sort_order` are
broken by cookbook priority (see [`metadata`](#metadata)) and then
alphabetically by name.

**Convention:** After sorting your recipes internally, assign `sort_order`
linearly based on position. For a list of `total` recipes, the recipe at
position `index` (starting from 0) gets:

```
if total <= 1:
    sort_order = 0
else:
    sort_order = (index * 100) / (total - 1)
```

This maps the first recipe to 0 and the last to 100, with intermediate values
spread evenly. The built-in cookbooks all use this convention.

**Example:** A git cookbook with 5 recipes sorted newest-first would output
`sort_order` values of 0, 25, 50, 75, 100. A GitHub cookbook with 3 items would
output 0, 50, 100. When combined, the globally sorted list interleaves them by
relevance rather than grouping by cookbook.

#### Equivalent recipes

Two cookbooks can offer recipes that cook the *same* environment under different
names — e.g. the GitHub cookbook's `repo#42` (a pull request) and the git
cookbook's `repo@pr-42` (the branch that PR created) both end up at the same git
worktree. The optional `"equivalent_to"` field declares the other names your
recipe is equivalent to, so enwiro shows the thing once instead of once per
cookbook:

```json
{"name":"repo#42","description":"[PR] Fix login","equivalent_to":["repo@pr-42"]}
```

Rules and behaviour:

- Names in `equivalent_to` are plain recipe/environment names — the same flat,
  globally-unique namespace `name` lives in. No cookbook prefix.
- enwiro treats it as undirected and transitive: the names a recipe links
  together form one equivalence group. When **any** name in a group matches an
  existing environment, every recipe in the group is hidden from `enwiro ls`.
- Hiding only happens once an equivalent has been cooked. While nothing
  equivalent exists yet, every recipe stays listed, so the user still chooses
  which one to cook.
- Only one side needs to declare the link; enwiro closes over it. The git
  cookbook can stay silent and the GitHub cookbook declare `["repo@pr-42"]` on
  `repo#42` — cooking either one then hides the other.
- Equivalence is evaluated from the current recipe list, so a recipe asserts its
  equivalence only while it is listed. If you declare another cookbook's name,
  you depend on that cookbook's naming scheme; keep such couplings deliberate.

### `cook <recipe_name>`

```
enwiro-cookbook-yourname cook my-project
```

Prepare an environment for the given recipe and print its **filesystem path**
to stdout. This is the directory that enwiro will symlink into `~/.enwiro_envs/`.

The path should be absolute. Enwiro trims surrounding whitespace.

```
/home/user/projects/my-project
```

This subcommand is where your cookbook does its real work - cloning a repo,
creating a worktree, setting up a directory, etc. If the environment already
exists (e.g., a previously cloned repo), just print the existing path.

Exit with code 0 on success. On failure, exit non-zero and write an error
message to stderr.

### `prune <recipe_name>`

```
enwiro-cookbook-yourname prune my-project
```

Tear down whatever `cook` materialized for the recipe (a worktree, a clone, a
scratch directory). This subcommand is **optional**: implement it only if
your cookbook creates something on disk that should go away with its
environment, and declare it with the `prune` capability in your
[`metadata`](#metadata) output. Enwiro never runs `prune` on a cookbook that
does not declare it. For one that does, enwiro calls it when environments are
removed (`enw rm`, `enw stale prune`), before the environments themselves are
deleted, and gives it 55 seconds.

Calls are per recipe, not per environment:

- Environments that share a recipe or a folder are removed together, with one
  call for each distinct recipe among them.
- The recipe may have no environment of its own: removing `foo+bar` calls
  `prune` for `foo` and for `bar`.
- Calls run in order of recipe name and stop at the first that is not removed.
  The earlier ones have already happened, and are repeated on a retry.
- Enwiro does not call `prune` for a recipe, or a recipe whose folder, an
  `evergreen` environment uses.

Print a JSON object to stdout and exit 0:

```json
{"status": "removed"}
```

Everything is gone.

```json
{"status": "kept", "reason": "uncommitted changes in /path/wt - commit or discard them, or run: git -C '/path/repo' worktree remove --force '/path/wt'"}
```

You could not (or must not) remove it. Enwiro keeps the environments, so the
user can run the removal again once they have dealt with it. Enwiro prints
`reason` verbatim on one line, and knows nothing about what it means, so say
which resource is affected and, if there is one, how the user can fix it.
Use `kept` for expected refusals such as unsaved work; never delete data the
user has not agreed to lose.

If there is nothing to tear down (the resource is already gone, or the
recipe is not one your cookbook materialized), print nothing and exit 0.

Make `prune` safe to repeat: after the user fixes the problem you reported,
the next call must succeed. Exit non-zero only when the cleanup itself failed
unexpectedly. A non-zero exit, a timeout or output enwiro cannot parse keeps
the environment and reports the failure to the user.

### `metadata`

```
enwiro-cookbook-yourname metadata
```

Print a JSON object to stdout describing your cookbook. This subcommand is
**required**; `{}` is a valid answer. If it fails (exits non-zero, prints
something else, or takes more than 5 seconds), enwiro lists and cooks with
defaults, but cannot tell whether your cookbook implements `prune`, so it
refuses to remove the cookbook's environments.

Enwiro may invoke your binary with subcommands you don't implement, like
`gear`. Your binary should therefore exit non-zero promptly on any
unrecognized subcommand, rather than falling back to its normal behavior.
Standard argument parsers (clap, argparse, a shell `case` with a `*)` arm)
already behave this way, so most cookbooks need no extra work to satisfy
this.

```json
{"defaultPriority": 40, "capabilities": [{"name": "listen"}]}
```

**Capabilities** declare which of these optional subcommands your cookbook
implements. Each entry is an object with a `name` (so future capabilities can
carry parameters); names the host doesn't recognize are ignored.

| Capability | Effect of declaring it |
|----------|----------|
| `listen` | The daemon spawns and supervises your [`listen`](#listen) subcommand |
| `prune`  | Enwiro runs [`prune`](#prune-recipe_name) when an environment is removed, and keeps the environment if it fails |

**Priority** controls the order your cookbook's recipes appear relative to other
cookbooks. Lower numbers appear first. If omitted, the default priority is 50.

The built-in cookbooks use:

| Cookbook  | Priority |
|----------|----------|
| git      | 10       |
| chezmoi  | 20       |
| github   | 30       |
| (default)| 50       |

When two cookbooks share the same priority, they are sorted alphabetically by
name.

Unknown fields in the JSON are ignored, so you can safely add your own
fields for forward compatibility.

### `listen`

```
enwiro-cookbook-yourname listen
```

**Optional.** Declare it via the `listen` capability in your
[`metadata`](#metadata) output, or the daemon will leave your cookbook
alone and never spawn it. A long-running subcommand: instead of exiting,
your binary stays running and the daemon reads newline-delimited JSON from
its stdout. Use it to
keep enwiro up to date when things change in the background - a repo gets a new
branch, a pull request is merged, and so on. Print an update line whenever
something changes, then go back to sleep. Each line is one of two kinds:

- **Updated recipe list:**
  `{"type":"recipes","data":[ ...recipes... ]}` - the full current set of
  recipes (the same objects [`list-recipes`](#list-recipes) prints), replacing
  whatever was sent before.
- **Status update:**
  `{"type":"status_changed","recipe":"<name>","status":{ ... }}` - marks one
  environment as finished or always-on, so its state shows up in `enw ls`
  without the user running `enw mark` by hand. The two statuses a cookbook may
  send are `{"type":"done"}` (the work is finished, e.g. the branch was merged)
  and `{"type":"evergreen"}` (an environment that is never "finished", like a
  dotfiles or notes directory, and that enwiro therefore refuses to remove).

**Cookbooks only ever set `done` or `evergreen`.** The `active` and `waiting`
statuses are the user's - they set those by hand with `enw mark`, and a cookbook
must never send them. If you're not sure an environment is done, send nothing.

#### Pattern recipes

A `recipes` update may also contain *pattern* items: regex claims over names
your cookbook can cook on demand without listing them. This is how the git
cookbook lets `my-project@some-new-branch` create the branch on the fly:

```json
{"pattern":"my-project@(?P<branch>.+)",
 "description":"Create new branch '{branch}' in my-project"}
```

- `pattern` replaces `name`: Rust `regex` syntax, emitted **unanchored** -
  enwiro anchors it to the whole recipe name.
- `description` is a template: `{group}` placeholders are filled from the
  capture groups and shown to the user on every pattern-routed cook.
- Escape literal text you interpolate: regex metacharacters in `pattern`,
  and `{` `}` `\` (as `\{` `\}` `\\`) in `description`. Rust:
  `enwiro_sdk::recipe_pattern::{escape, escape_template}`. Invalid entries
  are dropped with a daemon warning.
- Claim only what `cook` can handle - it will be called with any matching
  name. Exact recipes win over patterns; among patterns, cookbook priority
  decides.
- UIs never show pattern items (users type a matching name), and they only
  work on the `listen` stream, not `list-recipes`.

#### A note for Rust cookbooks

If you write your cookbook in Rust, you don't have to implement this loop or the
JSON formatting yourself. The `enwiro_sdk` crate provides two helpers in its
`listen` module, `serve` and `serve_updates`, that run the loop, format each
line correctly, and skip sending an update when nothing actually changed. Wrap
your "what are the current recipes and statuses?" logic in one of them and the
SDK handles the rest.

## Output Encoding

All stdout output must be valid UTF-8. If your binary produces invalid UTF-8,
enwiro treats it as an error.

## Error Handling

- **Exit code 0** means success - stdout is parsed as results.
- **Non-zero exit code** means failure - stdout is discarded and stderr is
  shown to the user as the error message.
- If `list-recipes` fails, enwiro skips your cookbook and continues with the
  others. Your cookbook failing does not break the overall recipe list.

## Example: A Minimal Cookbook in Bash

Here's a complete cookbook that discovers directories in `~/projects/`:

```bash
#!/usr/bin/env bash
set -euo pipefail

case "${1:-}" in
    list-recipes)
        # List project directories as JSON lines, sorted by modification time (newest first)
        for dir in $(ls -t ~/projects/); do
            if [ -d "$HOME/projects/$dir" ]; then
                printf '{"name":"%s"}\n' "$dir"
            fi
        done
        ;;
    cook)
        recipe="$2"
        path="$HOME/projects/$recipe"
        if [ -d "$path" ]; then
            echo "$path"
        else
            echo "Project not found: $recipe" >&2
            exit 1
        fi
        ;;
    metadata)
        echo '{"defaultPriority": 40}'
        ;;
    *)
        echo "Unknown subcommand: ${1:-}" >&2
        exit 1
        ;;
esac
```

Save this as `enwiro-cookbook-projects`, make it executable (`chmod +x`), and
place it anywhere on your `$PATH`. Enwiro will discover it as the `projects`
cookbook.

## Example: A Cookbook in Python

```python
#!/usr/bin/env python3
import json
import os
import sys

WORKSPACE_DIR = os.path.expanduser("~/workspace")

def list_recipes():
    if not os.path.isdir(WORKSPACE_DIR):
        return
    entries = sorted(
        os.listdir(WORKSPACE_DIR),
        key=lambda d: os.path.getmtime(os.path.join(WORKSPACE_DIR, d)),
        reverse=True,  # newest first
    )
    for name in entries:
        full = os.path.join(WORKSPACE_DIR, name)
        if os.path.isdir(full):
            print(json.dumps({"name": name}))

def cook(recipe_name):
    path = os.path.join(WORKSPACE_DIR, recipe_name)
    if not os.path.isdir(path):
        print(f"Not found: {recipe_name}", file=sys.stderr)
        sys.exit(1)
    print(path)

def metadata():
    print(json.dumps({"defaultPriority": 45}))

if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "list-recipes":
        list_recipes()
    elif cmd == "cook":
        cook(sys.argv[2])
    elif cmd == "metadata":
        metadata()
    else:
        print(f"Unknown subcommand: {cmd}", file=sys.stderr)
        sys.exit(1)
```

## How It All Fits Together

When a user runs `enw ls`, here's what happens:

1. Enwiro discovers all `enwiro-cookbook-*` binaries on `$PATH`.
2. It calls `metadata` on each to learn their priority (falling back to 50).
3. It calls `list-recipes` on each cookbook.
4. All recipes are collected into a single list and sorted globally by
   `(sort_order, cookbook priority, name)`. This means a highly relevant recipe
   from a low-priority cookbook can appear above a less relevant recipe from a
   high-priority cookbook.
5. Recipes that match an already-existing environment are filtered out (they
   can't be cooked again since the environment already exists).

When a user activates a recipe:

1. Enwiro calls `cook <recipe_name>` on the appropriate cookbook.
2. The returned path is symlinked into `~/.enwiro_envs/<recipe_name>/`.
3. The window manager workspace is switched to the new environment.

## Advanced: building on another cookbook

Most cookbooks are self-contained, so you can skip this section unless you need
it. Occasionally one cookbook wants to reuse an operation another already
implements.

The general-purpose way to do this, **which works no matter what language each
cookbook is written in**, is subprocess delegation: the daemon exposes a
`cookbook.invoke` call over its socket so one cookbook can ask another to run an
operation and hand back the result. Because it only relies on running a binary
and reading its output, it works across any language boundary.

If both cookbooks happen to be written in the same language, you can instead
depend on the other as a normal library and call its code directly - simpler
when it applies, but subprocess delegation is the option that always works.

## Tips

- **Keep `list-recipes` fast.** Enwiro caches recipe lists via a background
  daemon, but the first call (or a cache miss) runs synchronously. Avoid
  network calls in `list-recipes` if possible, or cache results yourself.
- **`cook` can be slow.** It's fine for `cook` to clone a repo, create a
  worktree, or do other setup work - the user expects to wait.
- **Idempotent cooking.** If `cook` is called for a recipe that was already
  cooked, just return the existing path. Don't fail or recreate.
- **Declare what you implement.** Without the matching capability, `listen`
  is never spawned and `prune` is never run.
- **Recipe names are identifiers.** Users type them (e.g., `enw activate
  my-project`), so keep them short and filesystem-friendly. Avoid spaces.
