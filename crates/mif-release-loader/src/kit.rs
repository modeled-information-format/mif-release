//! The loader conformance kit.
//!
//! [`run`] holds a loader to the seven rules of the loader contract
//! (`docs/reference/loader-contract.md`) and reports each rule by the name
//! the contract gives it. A loader's own tests call it through a
//! [`Harness`], which knows how to make an empty target for the loader and
//! how to look inside one.

use std::collections::BTreeSet;

use mif_problem::ToProblem;
use mif_release_core::index::Index;
use mif_release_core::profile::Status;
use mif_release_core::release::Release;
use mif_release_core::schema;
use serde_json::{Value, json};

use crate::{Action, DifferenceKind, Drift, Env, LoadError, Loader, Outcome, Plan, Run};

/// The rules of the contract, in its order, by their names in the kit.
pub const RULES: [&str; 7] = [
    "reads-verified-release",
    "matches-on-key",
    "never-deletes",
    "records-version",
    "idempotent",
    "credentials-from-environment",
    "fails-with-problem",
];

/// The value the kit gives every secret variable, so that finding it in a
/// document or in the target shows a credential was written.
pub const SECRET: &str = "kit-secret-5d0c2f6e-do-not-write";

/// Words that mark a name as a credential's.
const SECRET_WORDS: [&str; 5] = ["KEY", "SECRET", "TOKEN", "PASSWORD", "CREDENTIAL"];

/// What the kit found for one rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleResult {
    /// The rule's name in the kit.
    pub rule: &'static str,
    /// True when the loader meets the rule.
    pub ok: bool,
    /// What was wrong, or empty.
    pub detail: String,
}

/// One target for a loader: the configuration that names it and the
/// environment the loader is run with.
#[derive(Debug, Clone)]
pub struct Target {
    /// The loader's configuration.
    pub config: Value,
    /// The environment variables the loader is given.
    pub env: Env,
}

/// What the kit needs from a loader's tests.
pub trait Harness {
    /// The loader under test.
    fn loader(&self) -> &dyn Loader;

    /// A new, empty target. Each call gives a target of its own.
    ///
    /// # Errors
    ///
    /// Returns what went wrong, as text.
    fn fresh(&self) -> Result<Target, String>;

    /// The `id` of every item the target holds now, read from the target
    /// itself and not through the loader.
    ///
    /// # Errors
    ///
    /// Returns what went wrong, as text.
    fn held(&self, target: &Target) -> Result<BTreeSet<String>, String>;

    /// The bytes of everything the loader has written to the target, for
    /// the search for credentials.
    ///
    /// # Errors
    ///
    /// Returns what went wrong, as text.
    fn written(&self, target: &Target) -> Result<Vec<Vec<u8>>, String>;

    /// A target that cannot be reached, where the loader's kind of target
    /// can be unreachable.
    fn unreachable(&self) -> Option<Target> {
        None
    }
}

/// The two releases the kit carries: an earlier one, and a later one of the
/// same source in which at least one record was retired and one changed.
#[derive(Debug, Clone, Copy)]
pub struct Kit<'a> {
    /// The earlier release.
    pub first: &'a Release,
    /// The later release.
    pub second: &'a Release,
}

/// The names of the rules a loader does not meet.
#[must_use]
pub fn unmet(results: &[RuleResult]) -> Vec<&'static str> {
    results
        .iter()
        .filter(|result| !result.ok)
        .map(|result| result.rule)
        .collect()
}

type Check = fn(&dyn Harness, Kit<'_>) -> Result<(), String>;

/// Holds a loader to the seven rules. Returns one result for each rule, in
/// the order of [`RULES`].
#[must_use]
pub fn run(harness: &dyn Harness, kit: &Kit<'_>) -> Vec<RuleResult> {
    let checks: [Check; 7] = [
        reads_verified_release,
        matches_on_key,
        never_deletes,
        records_version,
        idempotent,
        credentials_from_environment,
        fails_with_problem,
    ];
    RULES
        .iter()
        .zip(checks)
        .map(|(rule, check)| {
            let outcome = check(harness, *kit);
            RuleResult {
                rule,
                ok: outcome.is_ok(),
                detail: outcome.err().unwrap_or_default(),
            }
        })
        .collect()
}

fn problem_of(error: &LoadError) -> String {
    error.to_problem().detail
}

/// Checks a document against the loader documents schema.
fn valid(verb: &str, document: &Value) -> Result<(), String> {
    schema::validate("loader-documents.schema.json", document)
        .map_err(|error| format!("the {verb} document is not valid: {error}"))
}

/// A target with the kit's value in every variable the loader calls secret.
fn fresh(harness: &dyn Harness) -> Result<Target, String> {
    let mut target = harness.fresh()?;
    for variable in harness
        .loader()
        .describe()
        .environment
        .iter()
        .filter(|variable| variable.secret)
    {
        target.env = target.env.with(&variable.name, SECRET);
    }
    Ok(target)
}

fn plan(harness: &dyn Harness, release: &Release, target: &Target) -> Result<Plan, String> {
    let run = Run {
        release,
        config: &target.config,
        env: &target.env,
    };
    let plan = harness
        .loader()
        .plan(&run)
        .map_err(|error| format!("plan failed: {}", problem_of(&error)))?;
    valid("plan", &plan.to_value())?;
    if !plan.items.is_sorted_by(|a, b| a.id <= b.id) {
        return Err("the plan's items are not sorted by id".to_owned());
    }
    Ok(plan)
}

fn apply(harness: &dyn Harness, release: &Release, target: &Target) -> Result<Outcome, String> {
    let run = Run {
        release,
        config: &target.config,
        env: &target.env,
    };
    let outcome = harness
        .loader()
        .apply(&run)
        .map_err(|error| format!("apply failed: {}", problem_of(&error)))?;
    valid("result", &outcome.to_value())?;
    if !outcome.ok {
        return Err(format!(
            "apply did not carry out every action: {}",
            outcome.to_value()["problems"]
        ));
    }
    Ok(outcome)
}

fn drift(harness: &dyn Harness, release: &Release, target: &Target) -> Result<Drift, String> {
    let run = Run {
        release,
        config: &target.config,
        env: &target.env,
    };
    let drift = harness
        .loader()
        .drift(&run)
        .map_err(|error| format!("drift failed: {}", problem_of(&error)))?;
    valid("drift", &drift.to_value())?;
    Ok(drift)
}

fn index(release: &Release) -> Result<Index, String> {
    release
        .index()
        .ok_or_else(|| format!("release {} has no readable index", release.version()))
}

/// A copy of `release` that holds only its own files and the outputs named.
fn only(release: &Release, outputs: &[String]) -> Release {
    let mut cut = release.clone();
    cut.files.retain(|path, _| {
        path.split_once('/')
            .is_none_or(|(output, _)| outputs.iter().any(|name| name == output))
    });
    cut
}

fn reads_verified_release(harness: &dyn Harness, kit: Kit<'_>) -> Result<(), String> {
    let description = harness.loader().describe();
    valid("description", &description.to_value())?;
    let listed: Vec<&str> = kit.first.manifest["outputs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|output| output["name"].as_str())
        .collect();
    if let Some(unknown) = description
        .reads
        .iter()
        .find(|name| !listed.contains(&name.as_str()))
    {
        return Err(format!(
            "it reads the output {unknown}, which the kit's release does not hold"
        ));
    }
    let target = fresh(harness)?;
    let before = harness.held(&target)?;
    let whole = plan(harness, kit.first, &target)?;
    let cut = plan(harness, &only(kit.first, &description.reads), &target)
        .map_err(|error| format!("with only the outputs it says it reads, {error}"))?;
    if whole != cut {
        return Err("its plan changes when the release holds only the outputs it says it reads; it reads something it does not declare".to_owned());
    }
    drift(harness, kit.first, &target)?;
    if harness.held(&target)? != before {
        return Err("plan or drift changed the target".to_owned());
    }
    Ok(())
}

fn matches_on_key(harness: &dyn Harness, kit: Kit<'_>) -> Result<(), String> {
    let (first, second) = (index(kit.first)?, index(kit.second)?);
    let target = fresh(harness)?;
    apply(harness, kit.first, &target)?;
    let plan = plan(harness, kit.second, &target)?;
    for item in &plan.items {
        let Some(key) = &item.key else { continue };
        if second.record(key).is_none() {
            return Err(format!(
                "the item {} carries the key {key}, which is not a record of the release",
                item.id
            ));
        }
        if !item.id.contains(key.as_str()) {
            return Err(format!(
                "the record item {} is not identified by its permanent key {key}",
                item.id
            ));
        }
        // A record renamed or moved between the releases is the same item.
        if first.record(key).is_some() && item.action == Action::Create {
            return Err(format!(
                "the record {key} was loaded from the earlier release and is planned as a create; it was not matched on its key"
            ));
        }
    }
    Ok(())
}

fn never_deletes(harness: &dyn Harness, kit: Kit<'_>) -> Result<(), String> {
    let (first, second) = (index(kit.first)?, index(kit.second)?);
    let target = fresh(harness)?;
    apply(harness, kit.first, &target)?;
    let before = harness.held(&target)?;
    let plan = plan(harness, kit.second, &target)?;
    let newly_retired = second.records.iter().filter(|record| {
        record.status == Status::Retired
            && first
                .record(&record.key)
                .is_some_and(|earlier| earlier.status != Status::Retired)
    });
    for record in newly_retired {
        let item = plan
            .items
            .iter()
            .find(|item| item.key.as_deref() == Some(record.key.as_str()));
        if item.is_some_and(|item| item.action != Action::Retire) {
            return Err(format!(
                "the release retires {} and the plan does not retire its item",
                record.key
            ));
        }
    }
    apply(harness, kit.second, &target)?;
    let after = harness.held(&target)?;
    if let Some(gone) = before.difference(&after).next() {
        return Err(format!(
            "the item {gone} was in the target after the earlier release and is gone after the later one"
        ));
    }
    Ok(())
}

fn records_version(harness: &dyn Harness, kit: Kit<'_>) -> Result<(), String> {
    let target = fresh(harness)?;
    if let Some(held) = plan(harness, kit.first, &target)?.target_release {
        return Err(format!("an empty target is said to hold release {held}"));
    }
    for release in [kit.first, kit.second] {
        apply(harness, release, &target)?;
        let version = Some(release.version().to_owned());
        if plan(harness, release, &target)?.target_release != version {
            return Err(format!(
                "after apply, plan does not read release {} back from the target",
                release.version()
            ));
        }
        if drift(harness, release, &target)?.target_release != version {
            return Err(format!(
                "after apply, drift does not read release {} back from the target",
                release.version()
            ));
        }
    }
    let stale = drift(harness, kit.first, &target)?;
    let mismatch = stale
        .differences
        .iter()
        .any(|difference| difference.kind == DifferenceKind::VersionMismatch);
    if stale.in_sync || !mismatch {
        return Err(
            "drift against a target that holds another release reports no version mismatch"
                .to_owned(),
        );
    }
    Ok(())
}

fn idempotent(harness: &dyn Harness, kit: Kit<'_>) -> Result<(), String> {
    let target = fresh(harness)?;
    let first = apply(harness, kit.first, &target)?;
    if first.summary.create == 0 {
        return Err("apply to an empty target created nothing".to_owned());
    }
    let again = apply(harness, kit.first, &target)?;
    if again.summary.changes() != 0 || !again.items.is_empty() {
        return Err(format!(
            "a second apply of the same release changed {} item(s)",
            again.items.len()
        ));
    }
    let drift = drift(harness, kit.first, &target)?;
    if !drift.in_sync {
        return Err(format!(
            "drift straight after apply reports {} difference(s); the first is {}",
            drift.differences.len(),
            json!(drift.differences[0])
        ));
    }
    let plan = plan(harness, kit.first, &target)?;
    if plan.summary.changes() != 0 {
        return Err("plan straight after apply still lists changes".to_owned());
    }
    Ok(())
}

fn names_a_secret(name: &str) -> bool {
    let upper = name.to_uppercase();
    SECRET_WORDS.iter().any(|word| upper.contains(word))
}

fn credentials_from_environment(harness: &dyn Harness, kit: Kit<'_>) -> Result<(), String> {
    let description = harness.loader().describe();
    if let Some(variable) = description
        .environment
        .iter()
        .find(|variable| !variable.secret && names_a_secret(&variable.name))
    {
        return Err(format!(
            "the variable {} looks like a credential and is not marked secret",
            variable.name
        ));
    }
    let properties = description
        .configuration
        .get("properties")
        .and_then(Value::as_object);
    if let Some(field) = properties
        .into_iter()
        .flat_map(|properties| properties.keys())
        .find(|field| names_a_secret(field))
    {
        return Err(format!(
            "the configuration field {field} looks like a credential; a configuration file never holds one"
        ));
    }
    let target = fresh(harness)?;
    let documents = [
        plan(harness, kit.first, &target)?.to_value(),
        apply(harness, kit.first, &target)?.to_value(),
        drift(harness, kit.first, &target)?.to_value(),
        description.to_value(),
    ];
    if documents
        .iter()
        .any(|document| document.to_string().contains(SECRET))
    {
        return Err("a document carries the value of a secret variable".to_owned());
    }
    let needle = SECRET.as_bytes();
    let written = harness.written(&target)?;
    if written
        .iter()
        .any(|bytes| bytes.windows(needle.len()).any(|window| window == needle))
    {
        return Err("the value of a secret variable was written to the target".to_owned());
    }
    Ok(())
}

/// Runs the three verbs and requires each to fail with a problem that
/// carries `exit_code` and names the loader.
fn fails(
    harness: &dyn Harness,
    release: &Release,
    target: &Target,
    exit_code: u8,
    case: &str,
) -> Result<(), String> {
    let loader = harness.loader();
    let name = loader.describe().loader.name;
    let run = Run {
        release,
        config: &target.config,
        env: &target.env,
    };
    let outcomes = [
        ("plan", loader.plan(&run).err()),
        ("apply", loader.apply(&run).err()),
        ("drift", loader.drift(&run).err()),
    ];
    for (verb, error) in outcomes {
        let Some(error) = error else {
            return Err(format!(
                "{verb} succeeded {case}; it must fail with a problem"
            ));
        };
        let problem = error.to_problem();
        if problem.exit_code != Some(exit_code) {
            return Err(format!(
                "{verb} {case} failed with exit code {:?}, not {exit_code}: {}",
                problem.exit_code, problem.detail
            ));
        }
        if !problem.detail.contains(&name) || problem.detail.contains(SECRET) {
            return Err(format!(
                "the problem from {verb} {case} does not name the loader, or carries a secret: {}",
                problem.detail
            ));
        }
    }
    Ok(())
}

fn fails_with_problem(harness: &dyn Harness, kit: Kit<'_>) -> Result<(), String> {
    let mut target = fresh(harness)?;
    let good = target.config.clone();
    if let Some(config) = target.config.as_object_mut() {
        config.insert("kitUnknownField".to_owned(), json!(true));
    }
    fails(
        harness,
        kit.first,
        &target,
        4,
        "with an unknown configuration field",
    )?;
    target.config = good;
    let reads = harness.loader().describe().reads;
    if !reads.is_empty() {
        fails(
            harness,
            &only(kit.first, &[]),
            &target,
            4,
            "on a release without the outputs it reads",
        )?;
    }
    if let Some(unreachable) = harness.unreachable() {
        fails(
            harness,
            kit.first,
            &unreachable,
            5,
            "on a target that cannot be reached",
        )?;
    }
    if harness.held(&target)?.iter().next().is_some() {
        return Err("a failed run left items in the target".to_owned());
    }
    Ok(())
}

/// The two committed fixture releases of a checkout of this repository, for
/// a loader's tests: the first release and the next one.
///
/// # Errors
///
/// Returns what could not be read.
pub fn fixture_releases(repository: &std::path::Path) -> Result<(Release, Release), String> {
    let open = |name: &str| {
        Release::open(&repository.join("fixtures/expected").join(name))
            .map_err(|error| error.to_string())
    };
    Ok((open("release")?, open("release-next")?))
}

/// A new, empty directory for a test's target, under the system's temporary
/// directory. `name` and a counter keep each call's directory apart.
///
/// # Errors
///
/// Returns what went wrong, as text.
pub fn scratch(name: &str) -> Result<std::path::PathBuf, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "mif-release-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Ok(dir)
}

/// Every file under `dir`, by its path relative to `dir` with forward
/// slashes. A directory that does not exist holds none.
///
/// # Errors
///
/// Returns what could not be read.
pub fn files_under(
    dir: &std::path::Path,
) -> Result<std::collections::BTreeMap<String, Vec<u8>>, String> {
    fn walk(
        root: &std::path::Path,
        dir: &std::path::Path,
        into: &mut std::collections::BTreeMap<String, Vec<u8>>,
    ) -> Result<(), String> {
        for entry in std::fs::read_dir(dir).map_err(|error| error.to_string())? {
            let path = entry.map_err(|error| error.to_string())?.path();
            if path.is_dir() {
                walk(root, &path, into)?;
            } else {
                let relative = path.strip_prefix(root).map_err(|error| error.to_string())?;
                into.insert(
                    relative.to_string_lossy().replace('\\', "/"),
                    std::fs::read(&path).map_err(|error| error.to_string())?,
                );
            }
        }
        Ok(())
    }
    let mut files = std::collections::BTreeMap::new();
    if dir.is_dir() {
        walk(dir, dir, &mut files)?;
    }
    Ok(files)
}
