//! Shared git helpers for cookbooks (behind the `git` feature) - most via
//! git2, `remove_worktree` by shelling out to the `git` binary instead
//! (see its own doc comment for why).
//!
//! Single source of truth for "what is this repo's remote default branch" -
//! the git and github cookbooks both fork new branches from it and must
//! agree on how it is resolved. Also owns worktree removal, for the same
//! reason: both cookbooks manage worktrees and must tear them down the
//! same safe way.

use std::path::Path;
use std::process::{Command, Output};

use crate::cookbook::PruneOutcome;

/// Variables git sets for its hooks, which would point a command at another
/// repository than the one named with `-C`.
const GIT_LOCATION_VARS: [&str; 4] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
];

/// What an unfinished rebase or `git am` leaves in a worktree's git directory.
const REBASE_STATE_DIRS: [&str; 2] = ["rebase-merge", "rebase-apply"];

/// Marks a [`REBASE_STATE_DIRS`] entry as belonging to `git am`.
const AM_MARKER: &str = "applying";

/// Remove a worktree via `git worktree remove`, run from inside its base
/// repository. Deliberately shells out to the real `git` binary rather
/// than using git2's lower-level `Worktree::prune` - only the CLI command
/// implements the "refuse if the worktree has uncommitted changes" safety
/// check this needs, and reimplementing that check risks missing an edge
/// case the CLI already handles correctly.
///
/// That check only looks at files, so a worktree holding history that
/// removal would lose is kept first (see [`history_at_risk`]). Ignored
/// files and worktrees nested inside this one are not checked.
///
/// Reports the outcome as a [`PruneOutcome`]: removed, or kept with a
/// one-line, human-readable reason (see [`kept_reason`]).
pub fn remove_worktree(repo_path: &Path, worktree_path: &Path) -> std::io::Result<PruneOutcome> {
    if let Some(reason) = history_at_risk(worktree_path) {
        return Ok(PruneOutcome::Kept { reason });
    }

    // With `status.showUntrackedFiles=no` configured, the check would not see
    // untracked files and removal would delete them.
    let output = git_in(repo_path)
        .args(["-c", "status.showUntrackedFiles=normal"])
        .arg("worktree")
        .arg("remove")
        .arg(worktree_path)
        .output()?;

    Ok(if output.status.success() {
        PruneOutcome::Removed
    } else {
        PruneOutcome::Kept {
            reason: kept_reason(
                repo_path,
                worktree_path,
                &String::from_utf8_lossy(&output.stderr),
            ),
        }
    })
}

fn git_in(dir: &Path) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(dir);
    for variable in GIT_LOCATION_VARS {
        command.env_remove(variable);
    }
    command
}

/// Why removing `worktree_path` would lose an unfinished rebase or commits
/// that no branch, tag or remote branch reaches. `None` when neither is at
/// risk. A check that cannot run counts as a reason to keep the worktree.
fn history_at_risk(worktree_path: &Path) -> Option<String> {
    // Not a worktree at all: `git worktree remove` reports that itself, and
    // git commands run here would answer for an enclosing repository.
    if !worktree_path.join(".git").exists() {
        return None;
    }
    check_history(worktree_path).unwrap_or_else(|error| {
        let path = worktree_path.display();
        Some(format!("could not check {path} for unsaved work: {error}"))
    })
}

fn check_history(worktree_path: &Path) -> Result<Option<String>, String> {
    // A paused rebase also has a detached HEAD, so it is checked first.
    if let Some(reason) = unfinished_rebase(worktree_path)? {
        return Ok(Some(reason));
    }
    unreachable_commits(worktree_path)
}

fn unfinished_rebase(worktree_path: &Path) -> Result<Option<String>, String> {
    let output = run_git(worktree_path, &["rev-parse", "--absolute-git-dir"])?;
    if !output.status.success() {
        return Err(first_error_line(&output));
    }
    let git_dir = Path::new(String::from_utf8_lossy(&output.stdout).trim_end()).to_path_buf();
    let Some(state_dir) = REBASE_STATE_DIRS
        .iter()
        .map(|name| git_dir.join(name))
        .find(|candidate| candidate.is_dir())
    else {
        return Ok(None);
    };
    let (operation, command) = if state_dir.join(AM_MARKER).exists() {
        ("git am", "am")
    } else {
        ("rebase", "rebase")
    };
    let path = worktree_path.display();
    Ok(Some(format!(
        "unfinished {operation} in {path} - finish it with: git -C '{path}' {command} --continue, \
         or drop it with: git -C '{path}' {command} --abort"
    )))
}

fn unreachable_commits(worktree_path: &Path) -> Result<Option<String>, String> {
    let head = run_git(worktree_path, &["symbolic-ref", "-q", "HEAD"])?;
    match head.status.code() {
        // HEAD is on a branch, which outlives the worktree.
        Some(0) => return Ok(None),
        // `-q` exits 1, silently, for a detached HEAD.
        Some(1) => {}
        _ => return Err(first_error_line(&head)),
    }
    let containing = run_git(
        worktree_path,
        &[
            "for-each-ref",
            "--count=1",
            "--contains=HEAD",
            "refs/heads",
            "refs/tags",
            "refs/remotes",
        ],
    )?;
    if !containing.status.success() {
        return Err(first_error_line(&containing));
    }
    if !containing.stdout.is_empty() {
        return Ok(None);
    }
    let path = worktree_path.display();
    Ok(Some(format!(
        "commits on no branch in {path} - keep them with: git -C '{path}' switch -c <branch-name>"
    )))
}

fn run_git(dir: &Path, args: &[&str]) -> Result<Output, String> {
    git_in(dir)
        .args(args)
        .output()
        .map_err(|error| format!("could not run git: {error}"))
}

/// The first non-empty line of git's stderr, without its severity prefix.
fn first_error_line(output: &Output) -> String {
    error_message(&String::from_utf8_lossy(&output.stderr)).to_string()
}

fn error_message(stderr: &str) -> &str {
    let first_line = stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    first_line
        .strip_prefix("fatal: ")
        .or_else(|| first_line.strip_prefix("error: "))
        .unwrap_or(first_line)
}

/// One actionable line out of `git worktree remove`'s stderr, which is
/// noisy (it repeats the path, and can run to several lines). Known shapes
/// get a manual fix the user can paste; anything else keeps git's first
/// line, so an unexpected failure is still reported rather than hidden.
fn kept_reason(repo_path: &Path, worktree_path: &Path, stderr: &str) -> String {
    let message = error_message(stderr);
    let path = worktree_path.display().to_string();
    let repo = repo_path.display();

    if message.contains("contains modified or untracked files") {
        format!(
            "uncommitted changes in {path} - commit or discard them, or run: \
             git -C '{repo}' worktree remove --force '{path}'"
        )
    } else if message.contains("locked working tree") {
        format!("{path} is locked - unlock it with: git -C '{repo}' worktree unlock '{path}'")
    } else if message.is_empty() {
        format!("git could not remove {path}")
    } else if message.contains(&path) {
        message.to_string()
    } else {
        format!("{path}: {message}")
    }
}

/// The remote default branch name: `origin/HEAD`'s target, else probe
/// `origin/main` and `origin/master`. `None` when the repo has no remote
/// default; what to do then is the caller's policy (the git cookbook falls
/// back to local HEAD, the github cookbook errors).
pub fn remote_default_branch(repo: &git2::Repository) -> Option<String> {
    if let Ok(reference) = repo.find_reference("refs/remotes/origin/HEAD")
        && let Ok(resolved) = reference.resolve()
        && let Ok(name) = resolved.shorthand()
    {
        return Some(name.strip_prefix("origin/").unwrap_or(name).to_string());
    }

    tracing::debug!("origin/HEAD is not set, probing for default branch");
    ["main", "master"]
        .iter()
        .find(|candidate| {
            repo.find_reference(&format!("refs/remotes/origin/{}", candidate))
                .is_ok()
        })
        .map(|name| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_with_commit(path: &std::path::Path) -> git2::Repository {
        let repo = git2::Repository::init(path).unwrap();
        let sig = git2::Signature::now("Test", "test@test.com").unwrap();
        {
            let tree_id = repo.index().unwrap().write_tree().unwrap();
            let tree = repo.find_tree(tree_id).unwrap();
            repo.commit(Some("HEAD"), &sig, &sig, "initial", &tree, &[])
                .unwrap();
        }
        repo
    }

    #[test]
    fn resolves_origin_head_target() {
        let tmp = tempfile::TempDir::new().unwrap();
        let remote_path = tmp.path().join("remote");
        repo_with_commit(&remote_path);
        let local =
            git2::Repository::clone(remote_path.to_str().unwrap(), tmp.path().join("local"))
                .unwrap();

        let default_branch = remote_default_branch(&local).unwrap();
        assert!(
            ["main", "master"].contains(&default_branch.as_str()),
            "got: {default_branch}"
        );
    }

    #[test]
    fn none_for_repo_without_remote() {
        let tmp = tempfile::TempDir::new().unwrap();
        let repo = repo_with_commit(tmp.path());
        assert_eq!(remote_default_branch(&repo), None);
    }

    fn add_worktree(repo: &git2::Repository, branch_name: &str, wt_path: &std::path::Path) {
        let commit = repo.head().unwrap().peel_to_commit().unwrap();
        let branch = repo.branch(branch_name, &commit, false).unwrap();
        let reference = branch.into_reference();
        let mut opts = git2::WorktreeAddOptions::new();
        opts.reference(Some(&reference));
        repo.worktree("test-wt", wt_path, Some(&opts)).unwrap();
    }

    #[test]
    fn removes_a_clean_worktree() {
        let tmp = tempfile::TempDir::new().unwrap();
        let repo_path = tmp.path().join("repo");
        let repo = repo_with_commit(&repo_path);
        let wt_path = tmp.path().join("wt");
        add_worktree(&repo, "feature", &wt_path);
        assert!(wt_path.exists());

        let outcome = remove_worktree(&repo_path, &wt_path).unwrap();
        assert_eq!(outcome, PruneOutcome::Removed);
        assert!(!wt_path.exists(), "worktree directory must be gone");
    }

    #[test]
    fn keeps_a_dirty_worktree() {
        let tmp = tempfile::TempDir::new().unwrap();
        let repo_path = tmp.path().join("repo");
        let repo = repo_with_commit(&repo_path);
        let wt_path = tmp.path().join("wt");
        add_worktree(&repo, "feature", &wt_path);
        std::fs::write(wt_path.join("dirty.txt"), b"uncommitted").unwrap();

        let outcome = remove_worktree(&repo_path, &wt_path).unwrap();
        let PruneOutcome::Kept { reason } = outcome else {
            panic!("a dirty worktree must be kept, got: {outcome:?}");
        };
        assert!(reason.contains("uncommitted changes"), "got: {reason}");
        assert!(
            reason.contains("--force"),
            "must hint the fix, got: {reason}"
        );
        assert!(wt_path.exists(), "dirty worktree must survive");
    }

    /// A repository with one clean worktree on the branch `feature`.
    fn repo_and_worktree() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let tmp = tempfile::TempDir::new().unwrap();
        let repo_path = tmp.path().join("repo");
        let repo = repo_with_commit(&repo_path);
        let wt_path = tmp.path().join("wt");
        add_worktree(&repo, "feature", &wt_path);
        (tmp, repo_path, wt_path)
    }

    /// Detach the worktree's HEAD onto a new commit that no ref reaches.
    fn commit_on_detached_head(wt_path: &Path) -> git2::Oid {
        let repo = git2::Repository::open(wt_path).unwrap();
        let sig = git2::Signature::now("Test", "test@test.com").unwrap();
        let parent = repo.head().unwrap().peel_to_commit().unwrap();
        repo.set_head_detached(parent.id()).unwrap();
        let tree = parent.tree().unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "detached work", &tree, &[&parent])
            .unwrap()
    }

    fn expect_kept(repo_path: &Path, wt_path: &Path) -> String {
        let outcome = remove_worktree(repo_path, wt_path).unwrap();
        let PruneOutcome::Kept { reason } = outcome else {
            panic!("the worktree must be kept, got: {outcome:?}");
        };
        assert!(wt_path.exists(), "a kept worktree must survive");
        reason
    }

    #[test]
    fn keeps_a_worktree_with_commits_on_no_branch() {
        let (_tmp, repo_path, wt_path) = repo_and_worktree();
        commit_on_detached_head(&wt_path);

        let reason = expect_kept(&repo_path, &wt_path);

        assert!(reason.contains("commits on no branch"), "got: {reason}");
        assert!(
            reason.contains("switch -c"),
            "must hint the fix, got: {reason}"
        );
    }

    #[test]
    fn removes_a_detached_worktree_whose_commit_a_remote_branch_reaches() {
        let (_tmp, repo_path, wt_path) = repo_and_worktree();
        let commit = commit_on_detached_head(&wt_path);
        git2::Repository::open(&repo_path)
            .unwrap()
            .reference("refs/remotes/origin/pushed", commit, false, "test")
            .unwrap();

        let outcome = remove_worktree(&repo_path, &wt_path).unwrap();

        assert_eq!(outcome, PruneOutcome::Removed);
    }

    #[test]
    fn keeps_a_clean_worktree_with_an_unfinished_rebase() {
        let (_tmp, repo_path, wt_path) = repo_and_worktree();
        let git_dir = git2::Repository::open(&wt_path)
            .unwrap()
            .path()
            .to_path_buf();
        std::fs::create_dir(git_dir.join("rebase-merge")).unwrap();

        let reason = expect_kept(&repo_path, &wt_path);

        assert!(reason.contains("unfinished rebase"), "got: {reason}");
        assert!(
            reason.contains("rebase --abort"),
            "must hint the fix, got: {reason}"
        );
    }

    #[test]
    fn names_git_am_when_that_is_what_is_unfinished() {
        let (_tmp, repo_path, wt_path) = repo_and_worktree();
        let git_dir = git2::Repository::open(&wt_path)
            .unwrap()
            .path()
            .to_path_buf();
        std::fs::create_dir(git_dir.join("rebase-apply")).unwrap();
        std::fs::write(git_dir.join("rebase-apply").join("applying"), b"").unwrap();

        let reason = expect_kept(&repo_path, &wt_path);

        assert!(reason.contains("am --abort"), "got: {reason}");
    }

    #[test]
    fn keeps_a_worktree_it_cannot_check() {
        let (_tmp, repo_path, wt_path) = repo_and_worktree();
        std::fs::write(wt_path.join(".git"), b"gitdir: /nonexistent\n").unwrap();

        let reason = expect_kept(&repo_path, &wt_path);

        assert!(reason.contains("could not check"), "got: {reason}");
    }

    #[test]
    fn keeps_untracked_files_even_when_git_is_configured_to_hide_them() {
        let (_tmp, repo_path, wt_path) = repo_and_worktree();
        git2::Repository::open(&repo_path)
            .unwrap()
            .config()
            .unwrap()
            .set_str("status.showUntrackedFiles", "no")
            .unwrap();
        std::fs::write(wt_path.join("untracked.txt"), b"mine").unwrap();

        let reason = expect_kept(&repo_path, &wt_path);

        assert!(reason.contains("uncommitted changes"), "got: {reason}");
        assert!(wt_path.join("untracked.txt").exists());
    }

    const REPO: &str = "/home/u/repo";
    const WT: &str = "/home/u/wt/feature";

    fn reason_for(stderr: &str) -> String {
        kept_reason(Path::new(REPO), Path::new(WT), stderr)
    }

    #[test]
    fn kept_reason_explains_dirty_worktree_with_a_manual_fix() {
        let reason = reason_for(&format!(
            "fatal: '{WT}' contains modified or untracked files, use --force to delete it\n"
        ));
        assert_eq!(
            reason,
            format!(
                "uncommitted changes in {WT} - commit or discard them, or run: \
                 git -C '{REPO}' worktree remove --force '{WT}'"
            )
        );
    }

    #[test]
    fn kept_reason_keeps_git_text_for_permission_denied() {
        let reason = reason_for(&format!(
            "error: failed to delete '{WT}': Permission denied\nsecond line noise\n"
        ));
        assert_eq!(
            reason,
            format!("failed to delete '{WT}': Permission denied")
        );
    }

    #[test]
    fn kept_reason_explains_locked_worktree() {
        let reason = reason_for(
            "fatal: cannot remove a locked working tree, lock reason: usb\n\
             use 'remove -f -f' to override or unlock first\n",
        );
        assert_eq!(
            reason,
            format!("{WT} is locked - unlock it with: git -C '{REPO}' worktree unlock '{WT}'")
        );
    }

    #[test]
    fn kept_reason_names_the_path_for_unrecognized_or_empty_stderr() {
        assert_eq!(
            reason_for("fatal: something new\n"),
            format!("{WT}: something new")
        );
        assert_eq!(reason_for(""), format!("git could not remove {WT}"));
    }
}
