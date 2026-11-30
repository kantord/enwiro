//! Per-environment metadata: the `meta.json` file the daemon and CLI both
//! write to. Owns the on-disk schema (`EnvStats`, `UserIntentSignals`),
//! the read/write helpers, and the data-collection functions that produce
//! entries on activation, switch, and recipe-cook events.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UserIntentSignals {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub activation_buffer: Vec<(i64, f64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub switch_buffer: Vec<(i64, f64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prep_buffer: Vec<(i64, f64)>,
}

/// Most recent timestamp in a single signal buffer, or `None` if it never
/// recorded one.
fn latest_timestamp(buffer: &[(i64, f64)]) -> Option<i64> {
    buffer.iter().map(|&(ts, _)| ts).max()
}

impl UserIntentSignals {
    /// Most recent timestamp across every signal buffer - "has anything at
    /// all touched this environment, and when". `None` if none of the
    /// buffers has ever recorded an event.
    pub fn most_recent(&self) -> Option<i64> {
        [
            latest_timestamp(&self.activation_buffer),
            latest_timestamp(&self.switch_buffer),
            latest_timestamp(&self.prep_buffer),
        ]
        .into_iter()
        .flatten()
        .max()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EnvStats {
    #[serde(flatten, default)]
    pub signals: UserIntentSignals,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Who last wrote `description` (ADR-0006). `None` for envs cooked
    /// before this field existed - not "manual", just unknown. Every
    /// `description` write through `record_cook_metadata_per_env` sets
    /// this to `Auto`; there is no manual-set path yet, so `Manual` is
    /// unused today but reserved for one, so it can check this field
    /// before overwriting instead of being silently clobbered on re-cook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_source: Option<DescriptionSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cookbook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    /// Name of the sub-symlink that represents this env's default project
    /// directory, for envs with more than one (e.g. composed environments,
    /// see #375). Absent for the common single-project case, where the
    /// same-named symlink is always used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_folder: Option<String>,
    /// What a composed environment (#375) was cooked from, one entry per
    /// part: removal links and cleans up by these (ADR-0008). Empty for
    /// every other environment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<CookedPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_log: Vec<EventLogEntry>,
    /// The intent this environment was cooked towards, if known (#756):
    /// derived from the cooked recipe's declared goal, or set manually via
    /// `enw goal set`. Unlike `description`/`recipe`/`cookbook`, mutable
    /// after first cook - `enw goal set`/`clear` update it directly, and a
    /// later re-cook only overwrites it when the recipe declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<GoalDetail>,
}

pub use enwiro_sdk::goal::GoalDetail;

/// One part of a composed environment, as it was cooked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CookedPart {
    pub cookbook: String,
    pub recipe: String,
    /// The folder the cookbook returned, canonicalized.
    pub folder: String,
}

/// Who last wrote an environment's `description` (ADR-0006).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DescriptionSource {
    Auto,
    Manual,
}

// The status schema lives in `enwiro-sdk` so cookbooks (which emit it on the
// `status_changed` wire event) and the daemon (which writes it to meta.json)
// share one definition. Re-exported here so existing call sites keep using
// `enwiro_daemon::meta::Status` etc. unchanged (#302).
pub use enwiro_sdk::status::{
    CookedPhase, DoneOutcome, Status, StatusDetail, is_cookbook_settable,
};

/// Provenance of a status change: who set it. Lets the daemon refuse to
/// overwrite a user-set status with an automatically-detected one (#302).
///
/// Serialized as a flat string for backward-compatible logs: `"user"`,
/// `"auto"` (CLI auto-mark, no cookbook), or `"auto:<cookbook>"` (a cookbook's
/// detector). Any unrecognized legacy value deserializes to `Auto` so it never
/// blocks an automatic update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusSource {
    User,
    Auto { cookbook: Option<String> },
}

impl StatusSource {
    /// True only for a manual user mark; the daemon must not overwrite these.
    pub fn is_user(&self) -> bool {
        matches!(self, StatusSource::User)
    }
}

impl From<enwiro_sdk::rpc::MarkSource> for StatusSource {
    /// CLI marks carry no cookbook name; an auto-mark from the CLI is plain
    /// `Auto`. A cookbook detector sets `Auto { cookbook: Some(..) }` directly.
    fn from(source: enwiro_sdk::rpc::MarkSource) -> Self {
        match source {
            enwiro_sdk::rpc::MarkSource::User => StatusSource::User,
            enwiro_sdk::rpc::MarkSource::Auto => StatusSource::Auto { cookbook: None },
        }
    }
}

impl std::fmt::Display for StatusSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StatusSource::User => f.write_str("user"),
            StatusSource::Auto { cookbook: None } => f.write_str("auto"),
            StatusSource::Auto {
                cookbook: Some(cookbook),
            } => write!(f, "auto:{cookbook}"),
        }
    }
}

impl std::str::FromStr for StatusSource {
    type Err = std::convert::Infallible;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "user" => StatusSource::User,
            other => StatusSource::Auto {
                cookbook: other.strip_prefix("auto:").map(str::to_string),
            },
        })
    }
}

impl Serialize for StatusSource {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for StatusSource {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(raw.parse().expect("StatusSource::from_str is infallible"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventLogEntry {
    #[serde(rename = "type")]
    pub event_type: EventType,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_by: Option<StatusSource>,
    pub started: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    StatusChange,
    #[serde(untagged)]
    Other(String),
}

pub fn now_utc() -> Timestamp {
    Timestamp::now()
}

pub fn now_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Load per-environment metadata from its meta.json file.
/// Returns default (empty) metadata on any error.
pub fn load_env_meta(env_dir: &Path) -> EnvStats {
    try_load_env_meta(env_dir).unwrap_or_default()
}

/// Like [`load_env_meta`], for callers that must not mistake unreadable
/// metadata for an environment that records nothing. A missing file is not an
/// error.
pub fn try_load_env_meta(env_dir: &Path) -> io::Result<EnvStats> {
    match fs::read_to_string(env_dir.join("meta.json")) {
        Ok(contents) => Ok(serde_json::from_str(&contents)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(EnvStats::default()),
        Err(error) => Err(error),
    }
}

/// Write `meta` as the environment's metadata.
///
/// Refuses to replace a file that cannot be read: `meta` would have been
/// built from nothing, so saving it would erase what the file records, such as
/// an `evergreen` status.
pub fn save_env_meta(env_dir: &Path, meta: &EnvStats) -> io::Result<()> {
    try_load_env_meta(env_dir).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "not overwriting {}, which cannot be read: {error}",
                env_dir.join("meta.json").display()
            ),
        )
    })?;
    let meta_path = env_dir.join("meta.json");
    enwiro_sdk::fs::atomic_write(&meta_path, serde_json::to_string(meta)?.as_bytes())
}

/// Record activation in per-env meta.json. Best-effort.
pub fn record_activation_per_env(env_dir: &Path) {
    if !env_dir.is_dir() {
        return;
    }
    let mut meta = load_env_meta(env_dir);
    meta.signals.activation_buffer.push((now_timestamp(), 1.0));
    meta.signals
        .activation_buffer
        .sort_by_key(|b| std::cmp::Reverse(b.0));
    meta.signals.activation_buffer.truncate(10);
    if let Err(e) = save_env_meta(env_dir, &meta) {
        tracing::warn!(error = %e, "Could not save environment metadata");
    }
}

/// Record a workspace switch event in per-env meta.json. Best-effort.
pub fn record_switch_per_env(env_dir: &Path, timestamp: i64) {
    if !env_dir.is_dir() {
        return;
    }
    let mut meta = load_env_meta(env_dir);

    let last_activation_ts = latest_timestamp(&meta.signals.activation_buffer);
    let last_switch_ts = latest_timestamp(&meta.signals.switch_buffer);
    let last_signal_ts = [last_activation_ts, last_switch_ts]
        .into_iter()
        .flatten()
        .max();

    meta.signals.switch_buffer.push((timestamp, 1.0));
    meta.signals
        .switch_buffer
        .sort_by_key(|b| std::cmp::Reverse(b.0));
    meta.signals.switch_buffer.truncate(25);

    const EIGHT_HOURS: i64 = 28800;
    if last_signal_ts.is_none_or(|last| timestamp - last > EIGHT_HOURS) {
        meta.signals.activation_buffer.push((timestamp, 0.4));
        meta.signals
            .activation_buffer
            .sort_by_key(|b| std::cmp::Reverse(b.0));
        meta.signals.activation_buffer.truncate(10);
    }

    if let Err(e) = save_env_meta(env_dir, &meta) {
        tracing::warn!(error = %e, "Could not save switch event");
    }
}

/// Record a `prep`-command event in per-env meta.json. Best-effort.
/// `prep_buffer` holds only the most recent event — repeated scripted
/// preps don't stack and can't drown out the activation signal.
pub fn record_prep_per_env(env_dir: &Path) {
    if !env_dir.is_dir() {
        return;
    }
    let mut meta = load_env_meta(env_dir);
    meta.signals.prep_buffer = vec![(now_timestamp(), 1.0)];
    if let Err(e) = save_env_meta(env_dir, &meta) {
        tracing::warn!(error = %e, "Could not save prep event");
    }
}

/// Save cookbook, recipe, description, goal, and main_folder metadata in
/// per-env meta.json. Best-effort.
///
/// `main_folder` is written unconditionally on every cook so that newly
/// cooked envs never depend on `resolve_project_symlink`'s same-named-symlink
/// fallback (#375) -- only envs cooked before this existed do.
///
/// `goal`, like `description`, is only overwritten when the recipe declares
/// one (#756): `None` leaves whatever goal is already recorded untouched, so
/// a manually-set goal (`enw goal set`) survives a re-cook of a recipe that
/// doesn't have a goal opinion.
///
/// `parts` is cleared, since this cook replaces whatever was there before;
/// a composed cook records its own with [`record_composed_parts_per_env`].
pub fn record_cook_metadata_per_env(
    env_dir: &Path,
    cookbook: &str,
    recipe: &str,
    description: Option<&str>,
    goal: Option<&GoalDetail>,
    main_folder: &str,
) {
    let mut meta = load_env_meta(env_dir);
    meta.cookbook = Some(cookbook.to_string());
    meta.recipe = Some(recipe.to_string());
    meta.main_folder = Some(main_folder.to_string());
    meta.parts.clear();
    if let Some(d) = description {
        meta.description = Some(d.to_string());
        meta.description_source = Some(DescriptionSource::Auto);
    }
    if let Some(g) = goal {
        meta.goal = Some(g.clone());
    }
    if let Err(e) = save_env_meta(env_dir, &meta) {
        tracing::warn!(error = %e, "Could not save environment metadata");
    }
}

/// Record what a composed environment was cooked from. Best-effort.
pub fn record_composed_parts_per_env(env_dir: &Path, parts: Vec<CookedPart>) {
    let mut meta = load_env_meta(env_dir);
    meta.parts = parts;
    if let Err(e) = save_env_meta(env_dir, &meta) {
        tracing::warn!(error = %e, "Could not save environment metadata");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Timestamps in `EventLogEntry` were previously written by chrono as
    /// RFC 3339 strings (e.g. with trailing fractional digits). `jiff`
    /// serializes the same wire format, and must keep deserializing every
    /// shape chrono ever wrote.
    #[test]
    fn event_log_timestamps_parse_legacy_chrono_output() {
        for json in [
            r#""2026-11-20T22:42:16Z""#,
            r#""2026-11-20T22:42:16.000000Z""#,
            r#""2026-11-20T22:42:16.123456789Z""#,
        ] {
            let entry: EventLogEntry = serde_json::from_str(&format!(
                r#"{{"type":"status_change","detail":"done","started":{json}}}"#
            ))
            .unwrap_or_else(|e| panic!("failed to parse {json}: {e}"));
            let expected: Timestamp = json
                .trim_matches('"')
                .parse()
                .expect("valid RFC 3339 test input");
            assert_eq!(entry.started, expected, "instant mismatch for {json}");
            assert!(entry.ended.is_none());
        }
    }

    /// `StatusSource` must round-trip through the flat legacy wire strings so
    /// existing `meta.json` logs keep deserializing unchanged.
    #[test]
    fn status_source_wire_format_roundtrips() {
        let cases = [
            (StatusSource::User, "\"user\""),
            (StatusSource::Auto { cookbook: None }, "\"auto\""),
            (
                StatusSource::Auto {
                    cookbook: Some("git".to_string()),
                },
                "\"auto:git\"",
            ),
        ];
        for (value, json) in cases {
            assert_eq!(serde_json::to_string(&value).unwrap(), json);
            assert_eq!(
                serde_json::from_str::<StatusSource>(json).unwrap(),
                value,
                "round-trip mismatch for {json}"
            );
        }
    }

    /// An unrecognized legacy `set_by` deserializes to `Auto` (never `User`)
    /// so it can never wrongly block an automatic update.
    #[test]
    fn status_source_unknown_legacy_value_is_auto() {
        let parsed: StatusSource = serde_json::from_str("\"something-else\"").unwrap();
        assert!(!parsed.is_user());
    }

    #[test]
    fn test_per_env_record_activation() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_activation_per_env(&env_dir);

        let meta = load_env_meta(&env_dir);
        assert_eq!(meta.signals.activation_buffer.len(), 1);
        assert!(meta.signals.activation_buffer[0].0 > 0);
    }

    #[test]
    fn test_per_env_record_activation_increments() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_activation_per_env(&env_dir);
        record_activation_per_env(&env_dir);

        let meta = load_env_meta(&env_dir);
        assert_eq!(meta.signals.activation_buffer.len(), 2);
    }

    #[test]
    fn test_per_env_record_prep_writes_distinct_buffer() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_prep_per_env(&env_dir);

        let meta = load_env_meta(&env_dir);
        assert!(
            meta.signals.activation_buffer.is_empty(),
            "prep must not write to activation_buffer"
        );
        assert_eq!(meta.signals.prep_buffer.len(), 1);
        assert!(meta.signals.prep_buffer[0].0 > 0);
        assert!(
            (meta.signals.prep_buffer[0].1 - 1.0).abs() < 1e-10,
            "prep event weight must be 1.0, got {}",
            meta.signals.prep_buffer[0].1
        );
    }

    /// Repeated preps must not stack — only the latest event is kept so
    /// scripted callers can't drown out the activation signal.
    #[test]
    fn test_per_env_record_prep_does_not_stack() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_prep_per_env(&env_dir);
        record_prep_per_env(&env_dir);
        record_prep_per_env(&env_dir);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.prep_buffer.len(),
            1,
            "prep_buffer must hold only the latest event"
        );
    }

    fn part(recipe: &str) -> CookedPart {
        CookedPart {
            cookbook: "git".to_string(),
            recipe: recipe.to_string(),
            folder: format!("/work/{recipe}"),
        }
    }

    #[test]
    fn composed_parts_are_saved_and_cleared_by_the_next_cook() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_composed_parts_per_env(&env_dir, vec![part("a"), part("b")]);
        assert_eq!(load_env_meta(&env_dir).parts, vec![part("a"), part("b")]);

        record_cook_metadata_per_env(&env_dir, "git", "a", None, None, "my-project");
        assert!(load_env_meta(&env_dir).parts.is_empty());
    }

    #[test]
    fn no_writer_replaces_metadata_it_cannot_read() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();
        let corrupt = r#"{"status":{"type":"evergreen"},"#;
        fs::write(env_dir.join("meta.json"), corrupt).unwrap();

        record_activation_per_env(&env_dir);
        record_switch_per_env(&env_dir, now_timestamp());
        record_prep_per_env(&env_dir);
        record_cook_metadata_per_env(&env_dir, "git", "a", None, None, "my-project");
        record_composed_parts_per_env(&env_dir, vec![part("a")]);
        let error = save_env_meta(&env_dir, &EnvStats::default()).unwrap_err();

        assert!(error.to_string().contains("meta.json"), "got: {error}");
        assert_eq!(
            fs::read_to_string(env_dir.join("meta.json")).unwrap(),
            corrupt
        );
    }

    #[test]
    fn meta_without_parts_still_loads() {
        let meta: EnvStats =
            serde_json::from_str(r#"{"cookbook":"composed","recipe":"a+b"}"#).unwrap();
        assert_eq!(meta.recipe.as_deref(), Some("a+b"));
        assert!(meta.parts.is_empty());
    }

    #[test]
    fn test_per_env_record_cook_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_cook_metadata_per_env(
            &env_dir,
            "github",
            "kantord/enwiro#325",
            Some("Fix auth bug"),
            None,
            "my-project",
        );

        let meta = load_env_meta(&env_dir);
        assert_eq!(meta.cookbook, Some("github".to_string()));
        assert_eq!(meta.recipe, Some("kantord/enwiro#325".to_string()));
        assert_eq!(meta.description, Some("Fix auth bug".to_string()));
        assert_eq!(meta.main_folder, Some("my-project".to_string()));
        assert_eq!(meta.description_source, Some(DescriptionSource::Auto));
    }

    #[test]
    fn test_record_cook_metadata_leaves_description_source_untouched_when_description_none() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_cook_metadata_per_env(
            &env_dir,
            "github",
            "kantord/enwiro#325",
            None,
            None,
            "my-project",
        );

        let meta = load_env_meta(&env_dir);
        assert_eq!(meta.description, None);
        assert_eq!(meta.description_source, None);
    }

    #[test]
    fn test_per_env_record_cook_metadata_persists_recipe() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_cook_metadata_per_env(
            &env_dir,
            "github",
            "owner/repo#42",
            None,
            None,
            "my-project",
        );

        let raw = fs::read_to_string(env_dir.join("meta.json")).unwrap();
        assert!(
            raw.contains("\"recipe\":\"owner/repo#42\""),
            "meta.json must include the recipe field: {raw}"
        );

        let meta = load_env_meta(&env_dir);
        assert_eq!(meta.recipe, Some("owner/repo#42".to_string()));
    }

    #[test]
    fn test_record_cook_metadata_writes_goal_when_some() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let goal = GoalDetail {
            kind: "github_issue".to_string(),
            label: "Fix auth bug".to_string(),
            detail: None,
        };
        record_cook_metadata_per_env(
            &env_dir,
            "github",
            "owner/repo#42",
            None,
            Some(&goal),
            "my-project",
        );

        let meta = load_env_meta(&env_dir);
        assert_eq!(meta.goal, Some(goal));
    }

    #[test]
    fn test_record_cook_metadata_preserves_goal_when_none() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let goal = GoalDetail {
            kind: "manual".to_string(),
            label: "Ship the release".to_string(),
            detail: None,
        };
        record_cook_metadata_per_env(
            &env_dir,
            "github",
            "owner/repo#42",
            None,
            Some(&goal),
            "my-project",
        );
        // Re-cook the same recipe with no goal opinion this time.
        record_cook_metadata_per_env(
            &env_dir,
            "github",
            "owner/repo#42",
            None,
            None,
            "my-project",
        );

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.goal,
            Some(goal),
            "a recook that declares no goal must not clobber a previously-set one"
        );
    }

    #[test]
    fn test_record_cook_metadata_overwrites_goal_when_recipe_declares_one() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let work_on = GoalDetail {
            kind: "work_on".to_string(),
            label: "Work on PR".to_string(),
            detail: None,
        };
        let fix_ci = GoalDetail {
            kind: "fix_ci".to_string(),
            label: "Fix CI for PR".to_string(),
            detail: None,
        };
        record_cook_metadata_per_env(
            &env_dir,
            "github",
            "owner/repo#42",
            None,
            Some(&work_on),
            "my-project",
        );
        record_cook_metadata_per_env(
            &env_dir,
            "github",
            "owner/repo#42@fix-ci",
            None,
            Some(&fix_ci),
            "my-project",
        );

        let meta = load_env_meta(&env_dir);
        assert_eq!(meta.goal, Some(fix_ci));
    }

    #[test]
    fn test_env_stats_goal_defaults_to_none_for_old_envs() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("legacy");
        fs::create_dir(&env_dir).unwrap();
        fs::write(
            env_dir.join("meta.json"),
            r#"{"cookbook":"github","description":"old env"}"#,
        )
        .unwrap();

        let meta = load_env_meta(&env_dir);
        assert_eq!(meta.goal, None);
    }

    #[test]
    fn test_env_stats_recipe_defaults_to_none_for_old_envs() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("legacy");
        fs::create_dir(&env_dir).unwrap();
        fs::write(
            env_dir.join("meta.json"),
            r#"{"cookbook":"github","description":"old env"}"#,
        )
        .unwrap();

        let meta = load_env_meta(&env_dir);
        assert_eq!(meta.recipe, None);
        assert_eq!(meta.cookbook, Some("github".to_string()));
    }

    #[test]
    fn test_per_env_load_missing_dir_returns_default() {
        let meta = load_env_meta(Path::new("/nonexistent/env/dir"));
        assert!(meta.signals.activation_buffer.is_empty());
        assert_eq!(meta.description, None);
    }

    #[test]
    fn test_per_env_metadata_preserves_activation_on_cook() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_activation_per_env(&env_dir);
        record_activation_per_env(&env_dir);
        record_cook_metadata_per_env(
            &env_dir,
            "git",
            "my/project",
            Some("My project"),
            None,
            "my-project",
        );

        let meta = load_env_meta(&env_dir);
        assert_eq!(meta.signals.activation_buffer.len(), 2);
        assert_eq!(meta.cookbook, Some("git".to_string()));
        assert_eq!(meta.recipe, Some("my/project".to_string()));
        assert_eq!(meta.description, Some("My project".to_string()));
    }

    #[test]
    fn test_activation_buffer_field_exists_and_defaults_empty() {
        let signals = UserIntentSignals::default();
        assert!(
            signals.activation_buffer.is_empty(),
            "activation_buffer must be empty by default"
        );
    }

    #[test]
    fn test_env_stats_serializes_activation_buffer_field_name() {
        let signals = UserIntentSignals {
            activation_buffer: vec![(1_700_000_000i64, 1.0f64)],
            ..Default::default()
        };
        let stats = EnvStats {
            signals,
            ..Default::default()
        };
        let json = serde_json::to_string(&stats).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            value.get("activation_buffer").is_some(),
            "activation_buffer must appear as a top-level JSON key in EnvStats"
        );
    }

    #[test]
    fn test_record_activation_pushes_entry_to_buffer() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let before = now_timestamp();
        record_activation_per_env(&env_dir);
        let after = now_timestamp();

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            1,
            "buffer must have exactly one entry after one activation"
        );
        let (ts, weight) = meta.signals.activation_buffer[0];
        assert!(
            ts >= before && ts <= after,
            "buffer entry timestamp must be within the recording window"
        );
        assert!(
            (weight - 1.0).abs() < 1e-10,
            "buffer entry weight must be 1.0"
        );
    }

    #[test]
    fn test_record_activation_appends_entries() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_activation_per_env(&env_dir);
        record_activation_per_env(&env_dir);
        record_activation_per_env(&env_dir);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            3,
            "buffer must grow by one entry per activation"
        );
        for &(_, weight) in &meta.signals.activation_buffer {
            assert!((weight - 1.0).abs() < 1e-10, "every weight must be 1.0");
        }
    }

    #[test]
    fn test_activation_buffer_capped_at_ten() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let old_ts: i64 = 1_000_000;
        let mut meta = load_env_meta(&env_dir);
        for _ in 0..10 {
            meta.signals.activation_buffer.push((old_ts, 1.0));
        }
        save_env_meta(&env_dir, &meta).unwrap();

        record_activation_per_env(&env_dir);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            10,
            "buffer must stay at capacity 10 after an 11th activation"
        );

        let newest_ts = meta.signals.activation_buffer[0].0;
        assert!(
            newest_ts > old_ts,
            "newest entry should be present after cap; got ts={newest_ts}"
        );
        assert_eq!(
            meta.signals.activation_buffer.last().unwrap().0,
            old_ts,
            "some pre-populated old entries must still be in the buffer after cap"
        );
    }

    #[test]
    fn test_switch_buffer_field_exists_and_defaults_empty() {
        let signals = UserIntentSignals::default();
        assert!(
            signals.switch_buffer.is_empty(),
            "switch_buffer must be empty by default"
        );
    }

    #[test]
    fn test_env_stats_serializes_switch_buffer_field_name() {
        let signals = UserIntentSignals {
            switch_buffer: vec![(1_700_000_000i64, 1.0f64)],
            ..Default::default()
        };
        let stats = EnvStats {
            signals,
            ..Default::default()
        };
        let json = serde_json::to_string(&stats).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            value.get("switch_buffer").is_some(),
            "switch_buffer must appear as a top-level JSON key in EnvStats"
        );
    }

    #[test]
    fn test_record_switch_per_env_pushes_entry() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let ts: i64 = 1_700_000_000;
        record_switch_per_env(&env_dir, ts);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.switch_buffer.len(),
            1,
            "switch_buffer must have exactly one entry after one call"
        );
        let (stored_ts, weight) = meta.signals.switch_buffer[0];
        assert_eq!(
            stored_ts, ts,
            "stored timestamp must match the provided one"
        );
        assert!(
            (weight - 1.0).abs() < 1e-10,
            "switch_buffer entry weight must be 1.0"
        );
    }

    #[test]
    fn test_record_switch_per_env_appends_entries() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_switch_per_env(&env_dir, 1_700_000_001);
        record_switch_per_env(&env_dir, 1_700_000_002);
        record_switch_per_env(&env_dir, 1_700_000_003);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.switch_buffer.len(),
            3,
            "switch_buffer must grow by one entry per call"
        );
        for &(_, weight) in &meta.signals.switch_buffer {
            assert!((weight - 1.0).abs() < 1e-10, "every weight must be 1.0");
        }
    }

    #[test]
    fn test_record_switch_per_env_buffer_sorted_descending() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_switch_per_env(&env_dir, 1_700_000_001);
        record_switch_per_env(&env_dir, 1_700_000_003);
        record_switch_per_env(&env_dir, 1_700_000_002);

        let meta = load_env_meta(&env_dir);
        let timestamps: Vec<i64> = meta
            .signals
            .switch_buffer
            .iter()
            .map(|&(ts, _)| ts)
            .collect();
        let mut sorted = timestamps.clone();
        sorted.sort_by(|a, b| b.cmp(a));
        assert_eq!(
            timestamps, sorted,
            "switch_buffer entries must be in descending timestamp order"
        );
    }

    #[test]
    fn test_switch_buffer_capped_at_twenty_five() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let old_ts: i64 = 1_000_000;
        let mut meta = load_env_meta(&env_dir);
        for _ in 0..25 {
            meta.signals.switch_buffer.push((old_ts, 1.0));
        }
        save_env_meta(&env_dir, &meta).unwrap();

        let new_ts: i64 = 1_700_000_000;
        record_switch_per_env(&env_dir, new_ts);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.switch_buffer.len(),
            25,
            "switch_buffer must stay at capacity 25 after a 26th entry"
        );

        let newest_ts = meta.signals.switch_buffer[0].0;
        assert_eq!(
            newest_ts, new_ts,
            "newest entry should be present after cap; got ts={newest_ts}"
        );
        assert_eq!(
            meta.signals.switch_buffer.last().unwrap().0,
            old_ts,
            "some pre-populated old entries must still be in the buffer after cap"
        );
    }

    #[test]
    fn test_record_switch_per_env_does_not_touch_activation_buffer() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        record_activation_per_env(&env_dir);
        record_switch_per_env(&env_dir, 1_700_000_000);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            1,
            "activation_buffer must be untouched by record_switch_per_env"
        );
    }

    #[test]
    fn test_old_json_without_switch_buffer_gives_empty_buffer() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();
        fs::write(
            env_dir.join("meta.json"),
            r#"{"activation_buffer":[[1700000000,1.0]]}"#,
        )
        .unwrap();

        let meta = load_env_meta(&env_dir);
        assert!(
            meta.signals.switch_buffer.is_empty(),
            "old JSON without switch_buffer key must deserialize to an empty buffer"
        );
    }

    #[test]
    fn test_record_switch_per_env_does_nothing_for_nonexistent_dir() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("nonexistent-env");
        assert!(
            !env_dir.exists(),
            "test precondition: env_dir must not exist before calling record_switch_per_env"
        );

        record_switch_per_env(&env_dir, 1_700_000_000);

        assert!(
            !env_dir.exists(),
            "record_switch_per_env must not create the env directory when it does not exist"
        );
    }

    #[test]
    fn test_record_switch_per_env_adds_synthetic_activation_when_no_prior_signals() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let ts: i64 = 1_700_000_000;
        record_switch_per_env(&env_dir, ts);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            1,
            "activation_buffer must contain exactly one synthetic entry after the first-ever switch"
        );
        let (entry_ts, entry_weight) = meta.signals.activation_buffer[0];
        assert_eq!(
            entry_ts, ts,
            "synthetic activation timestamp must match the switch timestamp"
        );
        assert!(
            (entry_weight - 0.4).abs() < 1e-10,
            "synthetic activation weight must be 0.4, got {entry_weight}"
        );
    }

    #[test]
    fn test_record_switch_per_env_adds_synthetic_activation_when_last_activation_over_8h_ago() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let ts: i64 = 1_700_000_000;
        let eight_hours_plus_one: i64 = 8 * 3600 + 1;
        let old_activation_ts = ts - eight_hours_plus_one;

        let mut meta = load_env_meta(&env_dir);
        meta.signals
            .activation_buffer
            .push((old_activation_ts, 1.0));
        save_env_meta(&env_dir, &meta).unwrap();

        record_switch_per_env(&env_dir, ts);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            2,
            "activation_buffer must gain a synthetic entry when last activation was >8h ago"
        );
        let (newest_ts, newest_weight) = meta.signals.activation_buffer[0];
        assert_eq!(
            newest_ts, ts,
            "synthetic activation timestamp must match the switch timestamp"
        );
        assert!(
            (newest_weight - 0.4).abs() < 1e-10,
            "synthetic activation weight must be 0.4, got {newest_weight}"
        );
    }

    #[test]
    fn test_record_switch_per_env_adds_synthetic_activation_when_last_switch_over_8h_ago() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let ts: i64 = 1_700_000_000;
        let eight_hours_plus_one: i64 = 8 * 3600 + 1;
        let old_switch_ts = ts - eight_hours_plus_one;

        let mut meta = load_env_meta(&env_dir);
        meta.signals.switch_buffer.push((old_switch_ts, 1.0));
        save_env_meta(&env_dir, &meta).unwrap();

        record_switch_per_env(&env_dir, ts);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            1,
            "activation_buffer must contain one synthetic entry when last switch was >8h ago"
        );
        let (entry_ts, entry_weight) = meta.signals.activation_buffer[0];
        assert_eq!(
            entry_ts, ts,
            "synthetic activation timestamp must match the switch timestamp"
        );
        assert!(
            (entry_weight - 0.4).abs() < 1e-10,
            "synthetic activation weight must be 0.4, got {entry_weight}"
        );
    }

    #[test]
    fn test_record_switch_per_env_no_synthetic_activation_when_last_signal_within_8h() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let ts: i64 = 1_700_000_000;
        let one_hour: i64 = 3600;
        let recent_activation_ts = ts - one_hour;

        let mut meta = load_env_meta(&env_dir);
        meta.signals
            .activation_buffer
            .push((recent_activation_ts, 1.0));
        save_env_meta(&env_dir, &meta).unwrap();

        record_switch_per_env(&env_dir, ts);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            1,
            "activation_buffer must remain unchanged when last signal was within 8h"
        );
        let (entry_ts, entry_weight) = meta.signals.activation_buffer[0];
        assert_eq!(
            entry_ts, recent_activation_ts,
            "the only entry must be the pre-existing activation, not a synthetic one"
        );
        assert!(
            (entry_weight - 1.0).abs() < 1e-10,
            "pre-existing activation weight must still be 1.0, got {entry_weight}"
        );
    }

    #[test]
    fn test_record_switch_per_env_no_synthetic_at_exact_8h_boundary() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let ts: i64 = 1_700_000_000;
        const EIGHT_HOURS: i64 = 28800;
        let boundary_activation_ts = ts - EIGHT_HOURS;

        let mut meta = load_env_meta(&env_dir);
        meta.signals
            .activation_buffer
            .push((boundary_activation_ts, 1.0));
        save_env_meta(&env_dir, &meta).unwrap();

        record_switch_per_env(&env_dir, ts);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            1,
            "activation_buffer must NOT gain a synthetic entry when gap == 28800 (boundary is exclusive)"
        );
        assert_eq!(
            meta.signals.activation_buffer[0].0, boundary_activation_ts,
            "the only entry must still be the pre-existing one, not a synthetic"
        );
    }

    #[test]
    fn test_record_switch_per_env_synthetic_injected_at_28801s_gap() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let ts: i64 = 1_700_000_000;
        let just_over_ts = ts - 28801;

        let mut meta = load_env_meta(&env_dir);
        meta.signals.activation_buffer.push((just_over_ts, 1.0));
        save_env_meta(&env_dir, &meta).unwrap();

        record_switch_per_env(&env_dir, ts);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            2,
            "activation_buffer must gain a synthetic entry when gap == 28801 (just over threshold)"
        );
        let (newest_ts, newest_weight) = meta.signals.activation_buffer[0];
        assert_eq!(
            newest_ts, ts,
            "synthetic activation timestamp must match the switch timestamp"
        );
        assert!(
            (newest_weight - 0.4).abs() < 1e-10,
            "synthetic activation weight must be 0.4, got {newest_weight}"
        );
    }

    #[test]
    fn test_record_switch_per_env_no_synthetic_when_switch_buffer_is_recent_activation_is_old() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let ts: i64 = 1_700_000_000;
        let old_activation_ts = ts - (8 * 3600 + 1);
        let recent_switch_ts = ts - 3600;

        let mut meta = load_env_meta(&env_dir);
        meta.signals
            .activation_buffer
            .push((old_activation_ts, 1.0));
        meta.signals.switch_buffer.push((recent_switch_ts, 1.0));
        save_env_meta(&env_dir, &meta).unwrap();

        record_switch_per_env(&env_dir, ts);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            1,
            "activation_buffer must NOT gain a synthetic entry when switch_buffer has a recent entry (1h ago)"
        );
        assert_eq!(
            meta.signals.activation_buffer[0].0, old_activation_ts,
            "the only entry must still be the original old activation, not a synthetic"
        );
    }

    #[test]
    fn test_record_switch_per_env_no_synthetic_when_activation_buffer_is_recent_switch_is_old() {
        let dir = tempfile::tempdir().unwrap();
        let env_dir = dir.path().join("my-project");
        fs::create_dir(&env_dir).unwrap();

        let ts: i64 = 1_700_000_000;
        let old_switch_ts = ts - (8 * 3600 + 1);
        let recent_activation_ts = ts - 3600;

        let mut meta = load_env_meta(&env_dir);
        meta.signals.switch_buffer.push((old_switch_ts, 1.0));
        meta.signals
            .activation_buffer
            .push((recent_activation_ts, 1.0));
        save_env_meta(&env_dir, &meta).unwrap();

        record_switch_per_env(&env_dir, ts);

        let meta = load_env_meta(&env_dir);
        assert_eq!(
            meta.signals.activation_buffer.len(),
            1,
            "activation_buffer must NOT gain a synthetic entry when activation_buffer has a recent entry (1h ago)"
        );
        assert_eq!(
            meta.signals.activation_buffer[0].0, recent_activation_ts,
            "the only entry must still be the original recent activation, not a synthetic"
        );
    }
}
