use anyhow::{Context, bail};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use enwiro_sdk::client::CookbookTrait;
use enwiro_sdk::cookbook::PruneOutcome;
use enwiro_sdk::process::ENWIRO_ENV_VAR;

use crate::CommandContext;
use crate::links::{EnvIndex, Protected, RecipeId};
use crate::progress::with_spinner;

/// Characters a shell takes literally anywhere in a word, besides
/// alphanumerics.
const SHELL_SAFE_PUNCTUATION: &str = "@%+=:,./_-";

#[derive(clap::Args)]
#[command(
    author,
    version,
    about = "Remove environments",
    long_about = "Remove environments, after each recipe they were cooked from has had a \
                  chance to clean up (e.g. a git worktree).\n\n\
                  Environments that share a recipe or a work folder are linked, as is a \
                  composed environment with its parts. Name all of them to remove any. If \
                  one cleanup keeps its resource or fails, every linked environment is \
                  kept.\n\n\
                  An `evergreen` environment cannot be removed until it has another status, \
                  and nothing it uses is cleaned up."
)]
pub struct RmArgs {
    /// Environments to remove
    #[arg(required = true, value_name = "NAME")]
    pub names: Vec<String>,
    /// Skip the confirmation prompt
    #[arg(short = 'y', long = "yes")]
    pub yes: bool,
}

pub fn rm<W: Write>(context: &mut CommandContext<W>, args: RmArgs) -> anyhow::Result<()> {
    let needs_attention = remove_named(
        &mut context.writer,
        Path::new(&context.config.workspaces_directory),
        &args.names,
        args.yes,
        std::env::var(ENWIRO_ENV_VAR).ok().as_deref(),
        &context.cookbooks,
    )?;
    context.exit_failure |= needs_attention;
    Ok(())
}

/// How removing a group of linked environments ended. Callers must look at
/// it: ignoring the cookbook's verdict is how a kept worktree used to be
/// reported as removed.
#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub(crate) enum RemoveOutcome {
    Removed,
    /// A cookbook could not fully clean up. Either it said so, or its cleanup
    /// failed. Every environment of the group is left in place, so removing
    /// them again retries.
    Kept {
        reason: String,
    },
    /// Its cleanups finished, but its own directory could not be deleted.
    Failed {
        reason: String,
    },
}

impl RemoveOutcome {
    /// Whether the user has something left to deal with, i.e. whether the
    /// command should exit non-zero.
    pub(crate) fn needs_attention(&self) -> bool {
        match self {
            RemoveOutcome::Removed => false,
            RemoveOutcome::Kept { .. } | RemoveOutcome::Failed { .. } => true,
        }
    }
}

#[derive(Debug)]
#[must_use]
pub(crate) struct GroupRemoval {
    /// What became of each member. One cleanup refusal keeps them all, but
    /// deleting them afterwards can fail for some and not others.
    pub outcomes: Vec<(String, RemoveOutcome)>,
    /// Cleanups skipped because an `evergreen` environment needs the resource.
    pub protected: Vec<Protected>,
}

/// The one-line report for `name`, shared by `enw rm` and
/// `enw stale prune`.
pub(crate) fn write_outcome<W: Write>(
    writer: &mut W,
    name: &str,
    outcome: &RemoveOutcome,
) -> anyhow::Result<()> {
    match outcome {
        RemoveOutcome::Removed => writeln!(writer, "✓ {name}"),
        RemoveOutcome::Kept { reason } => writeln!(writer, "✗ {name}  kept: {reason}"),
        RemoveOutcome::Failed { reason } => writeln!(writer, "✗ {name}  failed: {reason}"),
    }
    .context("Could not write to output")
}

/// Report every member of a group, then what was left on disk on purpose.
pub(crate) fn write_removal<W: Write>(
    writer: &mut W,
    removal: &GroupRemoval,
) -> anyhow::Result<()> {
    for (name, outcome) in &removal.outcomes {
        write_outcome(writer, name, outcome)?;
    }
    let any_removed = removal
        .outcomes
        .iter()
        .any(|(_, outcome)| *outcome == RemoveOutcome::Removed);
    if any_removed {
        for Protected { recipe, by } in &removal.protected {
            writeln!(writer, "  kept {recipe}: used by evergreen env {by}")
                .context("Could not write to output")?;
        }
    }
    Ok(())
}

/// Remove the environments the user named. Returns whether any was kept.
fn remove_named<W: Write>(
    writer: &mut W,
    workspaces_directory: &Path,
    names: &[String],
    yes: bool,
    active_env: Option<&str>,
    cookbooks: &[Box<dyn CookbookTrait>],
) -> anyhow::Result<bool> {
    if let Some(active) = active_env
        && names.iter().any(|name| name == active)
    {
        bail!(
            "cannot remove the currently active env '{active}'; deactivate first \
             (open a shell outside the env or unset {ENWIRO_ENV_VAR})"
        );
    }

    let mut index = EnvIndex::load(workspaces_directory)?;
    let mut groups = named_groups(&index, names)?;

    if !yes {
        if !crate::confirm::confirm(&confirmation_prompt(&groups))? {
            writeln!(writer, "Aborted.").context("Could not write to output")?;
            return Ok(false);
        }
        // Environments can be created or marked while the prompt waits.
        index = EnvIndex::load(workspaces_directory)?;
        groups = named_groups(&index, names)?;
    }

    let mut needs_attention = false;
    for group in &groups {
        let removal = remove_group(workspaces_directory, &index, group, cookbooks);
        write_removal(writer, &removal)?;
        needs_attention |= removal
            .outcomes
            .iter()
            .any(|(_, outcome)| outcome.needs_attention());
    }
    Ok(needs_attention)
}

/// The linked groups the names stand for. Refuses unless every name is a
/// removable environment and every group is named in full.
fn named_groups(index: &EnvIndex, names: &[String]) -> anyhow::Result<Vec<BTreeSet<String>>> {
    let mut groups: Vec<BTreeSet<String>> = Vec::new();
    for name in names {
        if !index.contains(name) {
            bail!("Environment \"{name}\" does not exist");
        }
        if index.is_evergreen(name) {
            bail!(
                "'{name}' is evergreen and cannot be removed - give it another status first: \
                 enw --env {} mark ready",
                shell_quote(name)
            );
        }
        if !groups.iter().any(|group| group.contains(name)) {
            groups.push(index.linked_group(name));
        }
    }

    let named: BTreeSet<&String> = names.iter().collect();
    let missing: Vec<&String> = groups
        .iter()
        .flatten()
        .filter(|member| !named.contains(member))
        .collect();
    if !missing.is_empty() {
        let command: Vec<String> = groups
            .iter()
            .flatten()
            .map(|member| shell_quote(member))
            .collect();
        bail!(
            "linked environments must be removed together, also name: {} - run: enw rm {}",
            quoted_list(missing),
            command.join(" ")
        );
    }
    Ok(groups)
}

fn confirmation_prompt(groups: &[BTreeSet<String>]) -> String {
    let members: Vec<&String> = groups.iter().flatten().collect();
    let noun = if members.len() == 1 { "env" } else { "envs" };
    format!("Remove {noun} {}?", quoted_list(members))
}

fn quoted_list<'a>(names: impl IntoIterator<Item = &'a String>) -> String {
    names
        .into_iter()
        .map(|name| format!("'{name}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `word` as it has to be typed in a shell command.
fn shell_quote(word: &str) -> String {
    let is_safe = |c: char| c.is_alphanumeric() || SHELL_SAFE_PUNCTUATION.contains(c);
    if !word.is_empty() && word.chars().all(is_safe) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// Clean up everything a linked group was cooked from, then delete its
/// environments. Their metadata is the only record of what to clean up, so it
/// outlives any cleanup that does not finish.
pub(crate) fn remove_group(
    workspaces_directory: &Path,
    index: &EnvIndex,
    group: &BTreeSet<String>,
    cookbooks: &[Box<dyn CookbookTrait>],
) -> GroupRemoval {
    let cleanups = index.cleanups(group);
    let env_paths: Vec<_> = group
        .iter()
        .map(|name| workspaces_directory.join(name))
        .collect();

    let cleanup = with_spinner(&format!("cleaning up {}...", quoted_list(group)), || {
        run_cleanups(&cleanups.run, cookbooks)
    });
    let kept = match cleanup {
        Ok(None) => None,
        Ok(Some(reason)) => Some(reason),
        Err(err) => Some(failed_cleanup_reason(&err, &env_paths)),
    };
    let outcomes = group
        .iter()
        .zip(&env_paths)
        .map(|(name, env_path)| {
            let outcome = match &kept {
                Some(reason) => RemoveOutcome::Kept {
                    reason: reason.clone(),
                },
                None => delete_env(name, env_path),
            };
            (name.clone(), outcome)
        })
        .collect();

    GroupRemoval {
        outcomes,
        protected: cleanups.protected,
    }
}

/// Why a group whose cleanup failed was kept, and the way out if the cleanup
/// cannot be fixed.
fn failed_cleanup_reason(error: &anyhow::Error, env_paths: &[PathBuf]) -> String {
    let paths: Vec<String> = env_paths
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    let dropped = if paths.len() == 1 {
        "the env (its"
    } else {
        "the envs (their"
    };
    format!(
        "cleanup failed: {error:#} - fix it and run again, or delete {} to drop {dropped} \
         resources stay on disk)",
        paths.join(" and ")
    )
}

/// Ask each recipe's cookbook to tear down whatever it materialized for it,
/// stopping at the first that keeps something: its reason is returned. A
/// cookbook that isn't loaded has nothing run for it.
fn run_cleanups(
    recipes: &[RecipeId],
    cookbooks: &[Box<dyn CookbookTrait>],
) -> anyhow::Result<Option<String>> {
    for recipe in recipes {
        let Some(cookbook) = cookbooks.iter().find(|c| c.name() == recipe.cookbook) else {
            continue;
        };
        if let Some(PruneOutcome::Kept { reason }) = cookbook.prune(&recipe.name)? {
            return Ok(Some(reason));
        }
    }
    Ok(None)
}

/// Delete an environment's own directory, or the link of a legacy one. What
/// links inside it point at is left alone.
fn delete_env(name: &str, env_path: &Path) -> RemoveOutcome {
    let deleted = fs::symlink_metadata(env_path).and_then(|meta| {
        if meta.is_dir() {
            fs::remove_dir_all(env_path)
        } else {
            fs::remove_file(env_path)
        }
    });
    match deleted {
        Ok(()) => RemoveOutcome::Removed,
        Err(error) => RemoveOutcome::Failed {
            reason: format!("cleaned up, but '{name}' could not be deleted: {error}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use std::cell::RefCell;
    use std::io::Cursor;
    use std::rc::Rc;

    use crate::test_utils::test_utilities::{
        AdapterLog, FailingCookbook, FakeContext, FakeCookbook, NotificationLog, context_object,
    };
    use enwiro_daemon::meta::EnvStats;

    /// What one `enw rm` run reported, and whether it asks for a failing
    /// exit status.
    #[derive(Debug)]
    struct Run {
        output: String,
        needs_attention: bool,
    }

    fn remove(
        workspaces: &Path,
        names: &[&str],
        yes: bool,
        active_env: Option<&str>,
        cookbooks: &[Box<dyn CookbookTrait>],
    ) -> anyhow::Result<Run> {
        let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
        let mut out: Cursor<Vec<u8>> = Cursor::new(vec![]);
        let needs_attention =
            remove_named(&mut out, workspaces, &names, yes, active_env, cookbooks)?;
        Ok(Run {
            output: String::from_utf8(out.into_inner()).unwrap(),
            needs_attention,
        })
    }

    fn write_meta_with_recipe(env_dir: &Path, cookbook: &str, recipe: &str) {
        let meta = EnvStats {
            cookbook: Some(cookbook.to_string()),
            recipe: Some(recipe.to_string()),
            ..Default::default()
        };
        fs::write(
            env_dir.join("meta.json"),
            serde_json::to_string(&meta).unwrap(),
        )
        .unwrap();
    }

    #[rstest]
    fn errors_when_env_does_not_exist(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (_temp_dir, context, _, _) = context_object;
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();

        let err = remove(&workspaces, &["ghost"], true, None, &[]).expect_err("must error");
        assert!(
            err.to_string().contains("\"ghost\""),
            "error must name the env: {err}"
        );
    }

    #[rstest]
    fn deletes_new_format_env_with_yes(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (_temp_dir, mut context, _, _) = context_object;
        context.create_mock_environment("foo");
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();
        let env_path = workspaces.join("foo");
        assert!(env_path.exists());

        let run = remove(&workspaces, &["foo"], true, None, &[]).expect("must succeed");

        assert_eq!(run.output, "✓ foo\n");
        assert!(!env_path.exists(), "env dir must be gone");
    }

    #[rstest]
    fn symlink_target_outside_env_survives_removal(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (temp_dir, context, _, _) = context_object;
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();

        let project_dir = temp_dir.path().join("project-target");
        fs::create_dir(&project_dir).unwrap();
        let sentinel = project_dir.join("KEEP_ME");
        fs::write(&sentinel, b"keep").unwrap();

        let env_dir = workspaces.join("foo");
        fs::create_dir(&env_dir).unwrap();
        let inner_symlink = env_dir.join("foo");
        std::os::unix::fs::symlink(&project_dir, &inner_symlink).unwrap();
        fs::write(env_dir.join("meta.json"), b"{}").unwrap();

        let run = remove(&workspaces, &["foo"], true, None, &[]).expect("must succeed");

        assert_eq!(run.output, "✓ foo\n");
        assert!(!env_dir.exists(), "env dir must be gone");
        assert!(
            project_dir.exists(),
            "project dir (symlink target) must survive"
        );
        assert!(
            sentinel.exists(),
            "sentinel inside project dir must survive"
        );
    }

    #[rstest]
    fn deletes_legacy_bare_symlink_env(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (temp_dir, context, _, _) = context_object;
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();

        let target = temp_dir.path().join("project-target");
        fs::create_dir(&target).unwrap();
        let sentinel = target.join("KEEP_ME");
        fs::write(&sentinel, b"keep").unwrap();

        let env_path = workspaces.join("legacy");
        std::os::unix::fs::symlink(&target, &env_path).unwrap();

        let run = remove(&workspaces, &["legacy"], true, None, &[]).expect("must succeed");

        assert_eq!(run.output, "✓ legacy\n");
        assert!(!env_path.exists(), "symlink must be gone");
        assert!(target.exists(), "symlink target must survive");
        assert!(sentinel.exists(), "target contents must survive");
    }

    #[rstest]
    fn non_tty_without_yes_refuses(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (_temp_dir, mut context, _, _) = context_object;
        context.create_mock_environment("foo");
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();
        let env_path = workspaces.join("foo");

        let err = remove(&workspaces, &["foo"], false, None, &[]).expect_err("must refuse");
        assert!(err.to_string().contains("-y"), "error must hint -y: {err}");
        assert!(env_path.exists(), "env must NOT be deleted");
    }

    #[rstest]
    fn refuses_active_env_even_with_yes(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (_temp_dir, mut context, _, _) = context_object;
        context.create_mock_environment("active-env");
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();
        let env_path = workspaces.join("active-env");

        let err = remove(&workspaces, &["active-env"], true, Some("active-env"), &[])
            .expect_err("must refuse");

        assert!(
            err.to_string().contains("active-env"),
            "error must name the env: {err}"
        );
        assert!(env_path.exists(), "env must NOT be deleted");
    }

    #[rstest]
    fn removes_the_env_after_the_cookbook_reports_its_resource_removed(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (_temp_dir, mut context, _, _) = context_object;
        context.create_mock_environment("foo");
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();
        let env_path = workspaces.join("foo");
        write_meta_with_recipe(&env_path, "git", "repo@branch");

        let cookbooks: Vec<Box<dyn CookbookTrait>> = vec![Box::new(
            FakeCookbook::new("git", vec![], vec![]).with_prune(PruneOutcome::Removed),
        )];

        let run = remove(&workspaces, &["foo"], true, None, &cookbooks).expect("must succeed");

        assert_eq!(run.output, "✓ foo\n");
        assert!(!env_path.exists(), "env dir must be gone");
    }

    #[rstest]
    fn keeps_the_env_when_the_cookbook_keeps_its_resource(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (_temp_dir, mut context, _, _) = context_object;
        context.create_mock_environment("foo");
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();
        let env_path = workspaces.join("foo");
        write_meta_with_recipe(&env_path, "git", "repo@branch");

        let cookbooks: Vec<Box<dyn CookbookTrait>> = vec![Box::new(
            FakeCookbook::new("git", vec![], vec![]).with_prune(PruneOutcome::Kept {
                reason: "uncommitted changes".to_string(),
            }),
        )];

        let run = remove(&workspaces, &["foo"], true, None, &cookbooks).expect("must succeed");

        assert_eq!(run.output, "✗ foo  kept: uncommitted changes\n");
        assert!(run.needs_attention);
        assert!(env_path.exists(), "env dir must survive so a retry works");
        assert!(
            env_path.join("meta.json").exists(),
            "meta.json records the cookbook and recipe a retry needs"
        );
    }

    #[rstest]
    fn keeps_the_env_and_says_how_to_drop_it_when_the_cookbook_prune_fails(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (_temp_dir, mut context, _, _) = context_object;
        context.create_mock_environment("foo");
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();
        let env_path = workspaces.join("foo");
        write_meta_with_recipe(&env_path, "git", "repo@branch");

        let cookbooks: Vec<Box<dyn CookbookTrait>> = vec![Box::new(FailingCookbook {
            cookbook_name: enwiro_sdk::plugin::PluginName::new("git").unwrap(),
        })];

        let run = remove(&workspaces, &["foo"], true, None, &cookbooks).expect("must succeed");

        assert_eq!(
            run.output,
            format!(
                "✗ foo  kept: cleanup failed: simulated failure - fix it and run again, \
                 or delete {} to drop the env (its resources stay on disk)\n",
                env_path.display()
            )
        );
        assert!(run.needs_attention);
        assert!(
            env_path.join("meta.json").exists(),
            "meta.json records the cookbook and recipe a retry needs"
        );
    }

    /// Records which recipe `prune` was called with, so the fallback test
    /// below can assert on it rather than just on whether pruning happened.
    struct RecordingCookbook {
        pruned: Rc<RefCell<Vec<String>>>,
    }

    impl CookbookTrait for RecordingCookbook {
        fn list_recipes(&self) -> anyhow::Result<Vec<enwiro_sdk::cookbook::Recipe>> {
            Ok(vec![])
        }
        fn cook(&self, _recipe: &str) -> anyhow::Result<String> {
            anyhow::bail!("not used in this test")
        }
        fn name(&self) -> &str {
            "git"
        }
        fn prune(&self, recipe: &str) -> anyhow::Result<Option<PruneOutcome>> {
            self.pruned.borrow_mut().push(recipe.to_string());
            Ok(Some(PruneOutcome::Removed))
        }
    }

    #[rstest]
    fn falls_back_to_the_env_name_as_recipe_when_meta_predates_that_field(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (_temp_dir, mut context, _, _) = context_object;
        context.create_mock_environment("costae@add-design-token-system");
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();
        let env_path = workspaces.join("costae@add-design-token-system");
        // Legacy meta.json shape: `cookbook` recorded, `recipe` never was.
        let meta = EnvStats {
            cookbook: Some("git".to_string()),
            ..Default::default()
        };
        fs::write(
            env_path.join("meta.json"),
            serde_json::to_string(&meta).unwrap(),
        )
        .unwrap();

        let pruned = Rc::new(RefCell::new(vec![]));
        let cookbooks: Vec<Box<dyn CookbookTrait>> = vec![Box::new(RecordingCookbook {
            pruned: pruned.clone(),
        })];

        let run = remove(
            &workspaces,
            &["costae@add-design-token-system"],
            true,
            None,
            &cookbooks,
        )
        .expect("must succeed");

        assert!(!run.needs_attention, "got: {}", run.output);
        assert_eq!(
            *pruned.borrow(),
            vec!["costae@add-design-token-system".to_string()],
            "must prune using the env's own directory name as the recipe \
             when meta.json has no recorded recipe"
        );
    }

    #[rstest]
    fn skips_pruning_for_an_env_with_no_recorded_cookbook(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let (_temp_dir, mut context, _, _) = context_object;
        context.create_mock_environment("foo");
        let workspaces = Path::new(&context.config.workspaces_directory).to_path_buf();

        // A cookbook whose `prune` always errors - proves the
        // no-cookbook-recorded case never reaches it (the env would
        // otherwise be kept).
        let cookbooks: Vec<Box<dyn CookbookTrait>> = vec![Box::new(FailingCookbook {
            cookbook_name: enwiro_sdk::plugin::PluginName::new("git").unwrap(),
        })];

        let run = remove(&workspaces, &["foo"], true, None, &cookbooks).expect("must succeed");

        assert_eq!(
            run.output, "✓ foo\n",
            "an env with no recorded cookbook/recipe must never invoke prune"
        );
        assert!(!workspaces.join("foo").exists());
    }

    fn report(name: &str, outcome: &RemoveOutcome) -> String {
        let mut out: Cursor<Vec<u8>> = Cursor::new(vec![]);
        write_outcome(&mut out, name, outcome).unwrap();
        String::from_utf8(out.into_inner()).unwrap()
    }

    #[test]
    fn reports_each_outcome_on_one_line() {
        assert_eq!(report("a", &RemoveOutcome::Removed), "✓ a\n");
        assert_eq!(
            report(
                "a",
                &RemoveOutcome::Kept {
                    reason: "dirty".to_string()
                }
            ),
            "✗ a  kept: dirty\n"
        );
    }

    #[test]
    fn only_a_kept_env_needs_attention() {
        assert!(!RemoveOutcome::Removed.needs_attention());
        assert!(
            RemoveOutcome::Kept {
                reason: String::new()
            }
            .needs_attention()
        );
    }

    /// Cooks nothing; records each cleanup it is asked for and keeps the
    /// recipes in `keeps`.
    struct ScriptedCookbook {
        pruned: Rc<RefCell<Vec<String>>>,
        keeps: Rc<RefCell<Vec<String>>>,
    }

    impl CookbookTrait for ScriptedCookbook {
        fn list_recipes(&self) -> anyhow::Result<Vec<enwiro_sdk::cookbook::Recipe>> {
            Ok(vec![])
        }
        fn cook(&self, _recipe: &str) -> anyhow::Result<String> {
            anyhow::bail!("not used in this test")
        }
        fn name(&self) -> &str {
            "git"
        }
        fn prune(&self, recipe: &str) -> anyhow::Result<Option<PruneOutcome>> {
            self.pruned.borrow_mut().push(recipe.to_string());
            if self.keeps.borrow().iter().any(|kept| kept == recipe) {
                return Ok(Some(PruneOutcome::Kept {
                    reason: format!("dirty {recipe}"),
                }));
            }
            Ok(Some(PruneOutcome::Removed))
        }
    }

    struct Linked {
        context: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
        pruned: Rc<RefCell<Vec<String>>>,
        keeps: Rc<RefCell<Vec<String>>>,
    }

    impl Linked {
        fn new(context: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog)) -> Self {
            Self {
                context,
                pruned: Rc::default(),
                keeps: Rc::default(),
            }
        }

        fn workspaces(&self) -> &Path {
            Path::new(&self.context.1.config.workspaces_directory)
        }

        fn env(&mut self, name: &str, recipe: &str) {
            self.context.1.create_mock_environment(name);
            write_meta_with_recipe(&self.workspaces().join(name), "git", recipe);
        }

        fn mark_evergreen(&self, name: &str) {
            let env_dir = self.workspaces().join(name);
            let mut meta = enwiro_daemon::meta::load_env_meta(&env_dir);
            meta.status = Some(enwiro_daemon::meta::Status::Evergreen);
            enwiro_daemon::meta::save_env_meta(&env_dir, &meta).unwrap();
        }

        fn remove(&self, names: &[&str]) -> anyhow::Result<Run> {
            let cookbooks: Vec<Box<dyn CookbookTrait>> = vec![Box::new(ScriptedCookbook {
                pruned: self.pruned.clone(),
                keeps: self.keeps.clone(),
            })];
            remove(self.workspaces(), names, true, None, &cookbooks)
        }

        fn exists(&self, name: &str) -> bool {
            self.workspaces().join(name).exists()
        }
    }

    #[rstest]
    fn refuses_one_of_a_linked_pair_and_prints_the_full_command(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let mut linked = Linked::new(context_object);
        linked.env("foo", "repo@x");
        linked.env("repo#1", "repo@x");

        let err = linked.remove(&["foo"]).expect_err("must refuse");

        assert_eq!(
            err.to_string(),
            "linked environments must be removed together, also name: 'repo#1' - \
             run: enw rm foo 'repo#1'"
        );
        assert!(linked.exists("foo") && linked.exists("repo#1"));
        assert!(linked.pruned.borrow().is_empty());
    }

    #[rstest]
    fn removes_a_fully_named_group_cleaning_its_recipe_once(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let mut linked = Linked::new(context_object);
        linked.env("foo", "repo@x");
        linked.env("alias", "repo@x");

        let run = linked.remove(&["foo", "alias"]).unwrap();

        assert_eq!(run.output, "✓ alias\n✓ foo\n");
        assert_eq!(*linked.pruned.borrow(), ["repo@x"]);
        assert!(!linked.exists("foo") && !linked.exists("alias"));
    }

    #[rstest]
    fn removes_unrelated_names_in_one_command(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let mut linked = Linked::new(context_object);
        linked.env("foo", "foo");
        linked.env("bar", "bar");
        linked.keeps.borrow_mut().push("foo".to_string());

        let run = linked.remove(&["foo", "bar"]).unwrap();

        assert_eq!(run.output, "✗ foo  kept: dirty foo\n✓ bar\n");
        assert!(run.needs_attention);
        assert!(linked.exists("foo") && !linked.exists("bar"));
    }

    #[rstest]
    fn a_kept_cleanup_stops_the_group_and_a_retry_finishes_it(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let mut linked = Linked::new(context_object);
        // Three recipes sharing one folder make one group.
        for name in ["c", "a", "b"] {
            linked.env(name, name);
        }
        let shared = linked.workspaces().join("a").join(".target");
        for name in ["b", "c"] {
            let link = linked.workspaces().join(name).join(name);
            fs::remove_file(&link).unwrap();
            std::os::unix::fs::symlink(&shared, &link).unwrap();
        }
        linked.keeps.borrow_mut().push("b".to_string());

        let run = linked.remove(&["a", "b", "c"]).unwrap();

        assert_eq!(*linked.pruned.borrow(), ["a", "b"]);
        assert_eq!(
            run.output,
            "✗ a  kept: dirty b\n✗ b  kept: dirty b\n✗ c  kept: dirty b\n"
        );
        assert!(["a", "b", "c"].iter().all(|name| linked.exists(name)));

        linked.keeps.borrow_mut().clear();
        linked.pruned.borrow_mut().clear();
        let retry = linked.remove(&["a", "b", "c"]).unwrap();

        assert!(!retry.needs_attention, "got: {}", retry.output);
        assert_eq!(*linked.pruned.borrow(), ["a", "b", "c"]);
        assert!(["a", "b", "c"].iter().all(|name| !linked.exists(name)));
    }

    #[rstest]
    fn refuses_an_evergreen_env_even_with_yes_until_it_has_another_status(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let mut linked = Linked::new(context_object);
        linked.env("notes", "notes");
        linked.mark_evergreen("notes");

        let err = linked.remove(&["notes"]).expect_err("must refuse");

        assert_eq!(
            err.to_string(),
            "'notes' is evergreen and cannot be removed - give it another status first: \
             enw --env notes mark ready"
        );
        assert!(linked.exists("notes"));

        write_meta_with_recipe(&linked.workspaces().join("notes"), "git", "notes");
        linked.remove(&["notes"]).unwrap();
        assert!(!linked.exists("notes"));
    }

    #[rstest]
    fn says_what_it_left_because_an_evergreen_env_uses_it(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let mut linked = Linked::new(context_object);
        linked.env("foo", "repo@x");
        linked.env("keeper", "repo@x");
        linked.mark_evergreen("keeper");

        let run = linked.remove(&["foo"]).unwrap();

        assert_eq!(
            run.output,
            "✓ foo\n  kept repo@x: used by evergreen env keeper\n"
        );
        assert!(linked.pruned.borrow().is_empty());
        assert!(!linked.exists("foo") && linked.exists("keeper"));
    }

    impl Linked {
        /// A composed environment named after its `git` parts.
        fn composed(&mut self, parts: &[&str]) -> String {
            let name = parts.join("+");
            self.context.1.create_mock_environment(&name);
            let env_dir = self.workspaces().join(&name);
            let wrapper = env_dir.join(&name);
            fs::remove_file(&wrapper).unwrap();
            fs::create_dir(&wrapper).unwrap();
            let meta = EnvStats {
                cookbook: Some("composed".to_string()),
                recipe: Some(name.clone()),
                main_folder: Some(name.clone()),
                parts: parts
                    .iter()
                    .map(|part| enwiro_daemon::meta::CookedPart {
                        cookbook: "git".to_string(),
                        recipe: part.to_string(),
                        folder: format!("/nonexistent/{part}"),
                    })
                    .collect(),
                ..Default::default()
            };
            enwiro_daemon::meta::save_env_meta(&env_dir, &meta).unwrap();
            name
        }
    }

    #[rstest]
    fn removing_a_composed_env_cleans_every_part_and_deletes_its_own_files(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let mut linked = Linked::new(context_object);
        let name = linked.composed(&["foo", "bar"]);
        let wrapper = linked.workspaces().join(&name).join(&name);
        fs::write(wrapper.join("notes.md"), b"mine").unwrap();

        let run = linked.remove(&[&name]).unwrap();

        assert_eq!(run.output, "✓ foo+bar\n");
        assert_eq!(*linked.pruned.borrow(), ["bar", "foo"]);
        assert!(!linked.exists(&name));
    }

    #[rstest]
    fn a_composed_env_must_be_named_with_an_env_of_its_part(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let mut linked = Linked::new(context_object);
        let name = linked.composed(&["foo", "bar"]);
        linked.env("foo", "foo");
        linked.keeps.borrow_mut().push("foo".to_string());

        linked.remove(&[&name]).expect_err("must refuse");
        let run = linked.remove(&[&name, "foo"]).unwrap();

        assert_eq!(
            run.output,
            "✗ foo  kept: dirty foo\n✗ foo+bar  kept: dirty foo\n"
        );
        assert!(linked.exists(&name) && linked.exists("foo"));
    }

    #[rstest]
    fn refuses_an_evergreen_env_before_asking_for_confirmation(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        let mut linked = Linked::new(context_object);
        linked.env("notes", "notes");
        linked.mark_evergreen("notes");

        let err =
            remove(linked.workspaces(), &["notes"], false, None, &[]).expect_err("must refuse");

        assert!(err.to_string().contains("is evergreen"), "got: {err}");
        assert!(linked.exists("notes"));
    }

    #[rstest]
    fn reports_each_env_truthfully_when_deleting_one_fails(
        context_object: (tempfile::TempDir, FakeContext, AdapterLog, NotificationLog),
    ) {
        use std::os::unix::fs::PermissionsExt;

        let mut linked = Linked::new(context_object);
        linked.env("a", "repo@x");
        linked.env("b", "repo@x");
        let locked = linked.workspaces().join("b").join("locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("file"), b"").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();

        let run = linked.remove(&["a", "b"]);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
        let run = run.unwrap();

        assert!(
            run.output
                .starts_with("✓ a\n✗ b  failed: cleaned up, but 'b' could not be deleted: "),
            "got: {}",
            run.output
        );
        assert!(run.needs_attention);
        assert!(!linked.exists("a") && linked.exists("b"));
    }

    #[test]
    fn quotes_only_what_a_shell_would_interpret() {
        assert_eq!(shell_quote("repo@x+y"), "repo@x+y");
        assert_eq!(shell_quote("repo#1"), "'repo#1'");
        assert_eq!(shell_quote("a'b"), r"'a'\''b'");
    }

    #[test]
    fn requires_at_least_one_name() {
        use clap::Parser;

        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            args: RmArgs,
        }

        assert!(Cli::try_parse_from(["rm"]).is_err());
        let parsed = Cli::try_parse_from(["rm", "a", "b", "-y"]).unwrap();
        assert_eq!(parsed.args.names, ["a", "b"]);
        assert!(parsed.args.yes);
    }
}
