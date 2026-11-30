//! Which environments enwiro's own records connect, and what removing a
//! connected group of them has to clean up (ADR-0008).
//!
//! Only records count: what lies inside a work folder never links
//! environments.

use anyhow::Context;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use enwiro_daemon::meta::{EnvStats, Status, load_env_meta, try_load_env_meta};
use enwiro_sdk::recipe_expr::COMPOSED_COOKBOOK_NAME;

use crate::environments::resolve_project_symlink;

/// A recipe as one cookbook knows it. Ordered by recipe name first, which is
/// the order cleanups run in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RecipeId {
    pub name: String,
    pub cookbook: String,
}

/// Something an environment's metadata says it uses.
#[derive(Debug, Clone)]
struct Record {
    /// `None` for a work folder no cookbook is recorded for.
    recipe: Option<RecipeId>,
    /// `None` only if the folder could not be determined.
    folder: Option<PathBuf>,
}

#[derive(Debug)]
struct EnvRecords {
    evergreen: bool,
    records: Vec<Record>,
}

/// A cleanup that must not run, because an `evergreen` environment records
/// the recipe or its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Protected {
    pub recipe: String,
    pub by: String,
}

/// What removing a group has to clean up, and what it must leave alone.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Cleanups {
    /// Each distinct recipe once, in the order to run them.
    pub run: Vec<RecipeId>,
    pub protected: Vec<Protected>,
}

/// The records of every environment, read once.
#[derive(Debug)]
pub(crate) struct EnvIndex {
    envs: BTreeMap<String, EnvRecords>,
    /// Each recorded by an `evergreen` environment, with that environment.
    protected_recipes: BTreeMap<RecipeId, String>,
    protected_folders: BTreeMap<PathBuf, String>,
}

impl EnvIndex {
    /// Fails if any environment's metadata cannot be read: it could be
    /// `evergreen`, or link to the environments being removed.
    pub(crate) fn load(workspaces_directory: &Path) -> anyhow::Result<Self> {
        let entries = fs::read_dir(workspaces_directory).with_context(|| {
            format!(
                "Could not read environments in {}",
                workspaces_directory.display()
            )
        })?;
        let mut envs = BTreeMap::new();
        for entry in entries {
            let entry = entry.context("Failed to read directory entry")?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let file_type = entry
                .file_type()
                .with_context(|| format!("Could not inspect environment '{name}'"))?;
            let records = if file_type.is_symlink() {
                legacy_records(&entry.path())
            } else if file_type.is_dir() {
                directory_records(&entry.path(), &name)?
            } else {
                continue;
            };
            envs.insert(name, records);
        }

        let mut protected_recipes = BTreeMap::new();
        let mut protected_folders = BTreeMap::new();
        for (name, env) in envs.iter().filter(|(_, env)| env.evergreen) {
            for record in &env.records {
                if let Some(recipe) = &record.recipe {
                    protected_recipes
                        .entry(recipe.clone())
                        .or_insert_with(|| name.clone());
                }
                if let Some(folder) = &record.folder {
                    protected_folders
                        .entry(folder.clone())
                        .or_insert_with(|| name.clone());
                }
            }
        }

        Ok(Self {
            envs,
            protected_recipes,
            protected_folders,
        })
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.envs.contains_key(name)
    }

    pub(crate) fn is_evergreen(&self, name: &str) -> bool {
        self.envs.get(name).is_some_and(|env| env.evergreen)
    }

    /// `name` and every environment connected to it, directly or through
    /// others. `evergreen` environments are never members, and nothing they
    /// record connects two environments.
    pub(crate) fn linked_group(&self, name: &str) -> BTreeSet<String> {
        let mut group = BTreeSet::from([name.to_string()]);
        let mut unvisited = vec![name.to_string()];
        while let Some(current) = unvisited.pop() {
            let Some(env) = self.envs.get(&current) else {
                continue;
            };
            for (other_name, other) in &self.envs {
                if !other.evergreen
                    && !group.contains(other_name)
                    && self.share_something(env, other)
                {
                    group.insert(other_name.clone());
                    unvisited.push(other_name.clone());
                }
            }
        }
        group
    }

    fn share_something(&self, a: &EnvRecords, b: &EnvRecords) -> bool {
        a.records.iter().any(|left| {
            b.records.iter().any(|right| {
                let same_recipe = left.recipe.as_ref().is_some_and(|recipe| {
                    right.recipe.as_ref() == Some(recipe)
                        && !self.protected_recipes.contains_key(recipe)
                });
                let same_folder = left.folder.as_ref().is_some_and(|folder| {
                    right.folder.as_ref() == Some(folder)
                        && !self.protected_folders.contains_key(folder)
                });
                same_recipe || same_folder
            })
        })
    }

    pub(crate) fn cleanups(&self, group: &BTreeSet<String>) -> Cleanups {
        let mut folders: BTreeMap<&RecipeId, Vec<&PathBuf>> = BTreeMap::new();
        for record in group
            .iter()
            .filter_map(|name| self.envs.get(name))
            .flat_map(|env| &env.records)
        {
            if let Some(recipe) = &record.recipe {
                folders.entry(recipe).or_default().extend(&record.folder);
            }
        }

        let mut cleanups = Cleanups::default();
        for (recipe, folders) in folders {
            let protector = self.protected_recipes.get(recipe).or_else(|| {
                folders
                    .iter()
                    .find_map(|folder| self.protected_folders.get(*folder))
            });
            match protector {
                Some(by) => cleanups.protected.push(Protected {
                    recipe: recipe.name.clone(),
                    by: by.clone(),
                }),
                None => cleanups.run.push(recipe.clone()),
            }
        }
        cleanups
    }
}

/// A legacy environment is a bare symlink to its work folder. A status marked
/// on it is written through the link, so that is read. It was never cooked
/// with a recorded recipe: a `meta.json` there may be the project's own.
fn legacy_records(link: &Path) -> EnvRecords {
    EnvRecords {
        evergreen: is_evergreen(&load_env_meta(link)),
        records: vec![Record {
            recipe: None,
            folder: link_target(link),
        }],
    }
}

fn directory_records(env_dir: &Path, name: &str) -> anyhow::Result<EnvRecords> {
    let meta = try_load_env_meta(env_dir).with_context(|| {
        format!(
            "Could not read {}, so nothing can be removed safely - fix or delete that file",
            env_dir.join("meta.json").display()
        )
    })?;
    let evergreen = is_evergreen(&meta);
    let records = if meta.cookbook.as_deref() == Some(COMPOSED_COOKBOOK_NAME) {
        // The wrapper folder is the environment's own; its parts are what
        // other environments can share.
        meta.parts
            .into_iter()
            .map(|part| Record {
                recipe: Some(RecipeId {
                    name: part.recipe,
                    cookbook: part.cookbook,
                }),
                // Resolved again, as the folder may have moved since the
                // cook and left a link behind.
                folder: Some(fs::canonicalize(&part.folder).unwrap_or_else(|_| part.folder.into())),
            })
            .collect()
    } else {
        // `recipe` is missing from older metadata; a plain environment's name
        // and recipe are the same string by convention. A wrong guess matches
        // nothing and its cleanup finds nothing.
        let recipe = meta.cookbook.map(|cookbook| RecipeId {
            name: meta.recipe.unwrap_or_else(|| name.to_string()),
            cookbook,
        });
        let folder = resolve_project_symlink(env_dir, name).and_then(|link| link_target(&link));
        vec![Record { recipe, folder }]
    };
    Ok(EnvRecords { evergreen, records })
}

/// Where `path` leads: resolved if it exists, otherwise as the link spells it,
/// so two environments left dangling at one place still compare equal.
fn link_target(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok().or_else(|| {
        let target = fs::read_link(path).ok()?;
        // A relative target is relative to the link's own directory.
        Some(path.parent()?.join(target))
    })
}

fn is_evergreen(meta: &EnvStats) -> bool {
    matches!(meta.status, Some(Status::Evergreen))
}

#[cfg(test)]
mod tests {
    use super::*;
    use enwiro_daemon::meta::{CookedPart, EnvStats, save_env_meta};

    struct Workspaces {
        root: tempfile::TempDir,
    }

    impl Workspaces {
        fn new() -> Self {
            Self {
                root: tempfile::tempdir().unwrap(),
            }
        }

        fn envs(&self) -> PathBuf {
            let envs = self.root.path().join("envs");
            fs::create_dir_all(&envs).unwrap();
            envs
        }

        fn folder(&self, name: &str) -> PathBuf {
            let folder = self.root.path().join("work").join(name);
            fs::create_dir_all(&folder).unwrap();
            folder.canonicalize().unwrap()
        }

        fn add(&self, name: &str, folder: &str, meta: EnvStats) {
            let env_dir = self.envs().join(name);
            fs::create_dir(&env_dir).unwrap();
            std::os::unix::fs::symlink(self.folder(folder), env_dir.join(name)).unwrap();
            save_env_meta(&env_dir, &meta).unwrap();
        }

        /// A `git` environment cooked from `recipe` into the folder of the
        /// same name.
        fn plain(&self, name: &str, recipe: &str) {
            self.add(name, recipe, plain_meta("git", recipe));
        }

        fn evergreen(&self, name: &str, recipe: &str) {
            let mut meta = plain_meta("git", recipe);
            meta.status = Some(Status::Evergreen);
            self.add(name, recipe, meta);
        }

        fn composed(&self, name: &str, parts: &[&str], status: Option<Status>) {
            let env_dir = self.envs().join(name);
            fs::create_dir_all(env_dir.join(name)).unwrap();
            let meta = EnvStats {
                cookbook: Some(COMPOSED_COOKBOOK_NAME.to_string()),
                recipe: Some(parts.join("+")),
                main_folder: Some(name.to_string()),
                parts: parts
                    .iter()
                    .map(|part| CookedPart {
                        cookbook: "git".to_string(),
                        recipe: part.to_string(),
                        folder: self.folder(part).to_str().unwrap().to_string(),
                    })
                    .collect(),
                status,
                ..Default::default()
            };
            save_env_meta(&env_dir, &meta).unwrap();
        }

        fn index(&self) -> EnvIndex {
            EnvIndex::load(&self.envs()).unwrap()
        }
    }

    fn plain_meta(cookbook: &str, recipe: &str) -> EnvStats {
        EnvStats {
            cookbook: Some(cookbook.to_string()),
            recipe: Some(recipe.to_string()),
            ..Default::default()
        }
    }

    fn names(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn recipe_names(cleanups: &Cleanups) -> Vec<&str> {
        cleanups
            .run
            .iter()
            .map(|recipe| recipe.name.as_str())
            .collect()
    }

    #[test]
    fn unrelated_environments_are_not_linked() {
        let ws = Workspaces::new();
        ws.plain("foo", "foo");
        ws.plain("bar", "bar");

        assert_eq!(ws.index().linked_group("foo"), names(&["foo"]));
    }

    #[test]
    fn aliases_of_one_recipe_are_linked_and_cleaned_once() {
        let ws = Workspaces::new();
        ws.plain("foo", "repo@x");
        ws.add("alias", "repo@x", plain_meta("git", "repo@x"));

        let index = ws.index();
        let group = index.linked_group("alias");

        assert_eq!(group, names(&["alias", "foo"]));
        assert_eq!(recipe_names(&index.cleanups(&group)), ["repo@x"]);
    }

    #[test]
    fn one_recipe_name_under_two_cookbooks_does_not_link() {
        let ws = Workspaces::new();
        ws.add("dotfiles", "dotfiles", plain_meta("chezmoi", "chezmoi"));
        ws.add("source", "source", plain_meta("git", "chezmoi"));

        assert_eq!(ws.index().linked_group("source"), names(&["source"]));
    }

    #[test]
    fn one_folder_under_two_recipes_links() {
        let ws = Workspaces::new();
        ws.add("a", "shared", plain_meta("git", "a"));
        ws.add("b", "shared", plain_meta("github", "b"));

        assert_eq!(ws.index().linked_group("a"), names(&["a", "b"]));
    }

    #[test]
    fn an_environment_without_a_cookbook_links_by_its_folder() {
        let ws = Workspaces::new();
        ws.plain("foo", "foo");
        ws.add("manual", "foo", EnvStats::default());

        let index = ws.index();
        let group = index.linked_group("manual");

        assert_eq!(group, names(&["foo", "manual"]));
        assert_eq!(recipe_names(&index.cleanups(&group)), ["foo"]);
    }

    #[test]
    fn dangling_environments_pointing_at_one_place_are_linked() {
        let ws = Workspaces::new();
        ws.add("a", "gone", plain_meta("git", "a"));
        ws.add("b", "gone", plain_meta("git", "b"));
        fs::remove_dir(ws.folder("gone")).unwrap();

        assert_eq!(ws.index().linked_group("a"), names(&["a", "b"]));
    }

    #[test]
    fn a_legacy_symlink_links_by_folder_and_ignores_the_projects_meta_json() {
        let ws = Workspaces::new();
        ws.plain("foo", "foo");
        let folder = ws.folder("foo");
        fs::write(
            folder.join("meta.json"),
            r#"{"cookbook":"git","recipe":"unrelated"}"#,
        )
        .unwrap();
        std::os::unix::fs::symlink(&folder, ws.envs().join("legacy")).unwrap();

        let index = ws.index();

        assert_eq!(index.linked_group("legacy"), names(&["foo", "legacy"]));
        assert_eq!(index.cleanups(&names(&["legacy"])), Cleanups::default());
    }

    #[test]
    fn a_legacy_environment_marked_evergreen_is_evergreen() {
        let ws = Workspaces::new();
        let folder = ws.folder("foo");
        fs::write(
            folder.join("meta.json"),
            r#"{"status":{"type":"evergreen"}}"#,
        )
        .unwrap();
        std::os::unix::fs::symlink(&folder, ws.envs().join("legacy")).unwrap();

        assert!(ws.index().is_evergreen("legacy"));
    }

    #[test]
    fn dangling_relative_links_in_different_directories_do_not_link() {
        let ws = Workspaces::new();
        for name in ["a", "b"] {
            let env_dir = ws.envs().join(name);
            fs::create_dir(&env_dir).unwrap();
            std::os::unix::fs::symlink("missing", env_dir.join(name)).unwrap();
        }

        assert_eq!(ws.index().linked_group("a"), names(&["a"]));
    }

    #[test]
    fn unreadable_metadata_stops_the_whole_index_from_loading() {
        let ws = Workspaces::new();
        ws.plain("foo", "foo");
        ws.plain("broken", "broken");
        fs::write(ws.envs().join("broken").join("meta.json"), "{not json").unwrap();

        let error = EnvIndex::load(&ws.envs()).unwrap_err();

        assert!(
            format!("{error:#}").contains("broken/meta.json"),
            "got: {error:#}"
        );
    }

    #[test]
    fn a_legacy_environment_ignores_an_unreadable_project_meta_json() {
        let ws = Workspaces::new();
        let folder = ws.folder("foo");
        fs::write(folder.join("meta.json"), "{not json").unwrap();
        std::os::unix::fs::symlink(&folder, ws.envs().join("legacy")).unwrap();

        assert!(ws.index().contains("legacy"));
    }

    #[test]
    fn a_moved_part_folder_still_links_through_the_link_left_behind() {
        let ws = Workspaces::new();
        ws.composed("foo+bar", &["foo", "bar"], Some(Status::Evergreen));
        let old = ws.folder("foo");
        let new = old.with_file_name("moved");
        fs::rename(&old, &new).unwrap();
        std::os::unix::fs::symlink(&new, &old).unwrap();
        // Another recipe, so only the folder connects it to the part.
        ws.add("other", "moved", plain_meta("github", "other"));

        let index = ws.index();

        assert_eq!(
            index.cleanups(&index.linked_group("other")).protected,
            vec![Protected {
                recipe: "other".to_string(),
                by: "foo+bar".to_string()
            }]
        );
    }

    #[test]
    fn a_composed_environment_links_to_its_parts_and_through_them() {
        let ws = Workspaces::new();
        ws.plain("foo", "foo");
        ws.plain("bar", "bar");
        ws.composed("foo+bar", &["foo", "bar"], None);

        let index = ws.index();
        let group = index.linked_group("foo");

        assert_eq!(group, names(&["bar", "foo", "foo+bar"]));
        assert_eq!(recipe_names(&index.cleanups(&group)), ["bar", "foo"]);
    }

    #[test]
    fn a_composed_environment_alone_cleans_every_part() {
        let ws = Workspaces::new();
        ws.composed("foo+bar", &["foo", "bar"], None);

        let index = ws.index();
        let group = index.linked_group("foo+bar");

        assert_eq!(recipe_names(&index.cleanups(&group)), ["bar", "foo"]);
    }

    #[test]
    fn a_composed_environment_without_recorded_parts_links_to_nothing() {
        let ws = Workspaces::new();
        ws.plain("foo", "foo");
        ws.composed("old", &[], None);

        let index = ws.index();

        assert_eq!(index.linked_group("foo"), names(&["foo"]));
        assert_eq!(index.cleanups(&names(&["old"])), Cleanups::default());
    }

    #[test]
    fn an_evergreen_part_does_not_connect_and_is_never_cleaned() {
        let ws = Workspaces::new();
        ws.plain("foo", "foo");
        ws.plain("bar", "bar");
        ws.evergreen("notes", "notes");
        ws.composed("foo+notes", &["foo", "notes"], None);
        ws.composed("bar+notes", &["bar", "notes"], None);

        let index = ws.index();
        let group = index.linked_group("foo");

        assert_eq!(group, names(&["foo", "foo+notes"]));
        assert_eq!(
            index.cleanups(&group),
            Cleanups {
                run: vec![RecipeId {
                    name: "foo".to_string(),
                    cookbook: "git".to_string()
                }],
                protected: vec![Protected {
                    recipe: "notes".to_string(),
                    by: "notes".to_string()
                }],
            }
        );
    }

    #[test]
    fn an_evergreen_composed_environment_protects_every_part() {
        let ws = Workspaces::new();
        ws.plain("foo", "foo");
        ws.composed("foo+bar", &["foo", "bar"], Some(Status::Evergreen));
        ws.composed("foo+baz", &["foo", "baz"], None);

        let index = ws.index();
        let group = index.linked_group("foo");

        assert_eq!(group, names(&["foo"]));
        assert!(index.cleanups(&group).run.is_empty());
        assert_eq!(index.linked_group("foo+baz"), names(&["foo+baz"]));
        assert_eq!(recipe_names(&index.cleanups(&names(&["foo+baz"]))), ["baz"]);
    }

    #[test]
    fn a_protected_folder_blocks_another_recipes_cleanup() {
        let ws = Workspaces::new();
        ws.evergreen("keeper", "shared");
        ws.add("other", "shared", plain_meta("github", "other"));

        let index = ws.index();
        let group = index.linked_group("other");

        assert_eq!(group, names(&["other"]));
        assert_eq!(
            index.cleanups(&group).protected,
            vec![Protected {
                recipe: "other".to_string(),
                by: "keeper".to_string()
            }]
        );
    }

    #[test]
    fn an_environment_missing_its_recipe_uses_its_name() {
        let ws = Workspaces::new();
        ws.add(
            "legacy",
            "legacy",
            EnvStats {
                cookbook: Some("git".to_string()),
                ..Default::default()
            },
        );

        let index = ws.index();

        assert_eq!(
            recipe_names(&index.cleanups(&names(&["legacy"]))),
            ["legacy"]
        );
    }
}
