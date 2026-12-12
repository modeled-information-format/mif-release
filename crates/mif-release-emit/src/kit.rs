//! The output conformance kit.
//!
//! [`run`] holds one output to the seven rules of the output contract and
//! reports each rule by its name. An output that is registered but
//! incomplete fails by rule name, not by a generic error. The kit is public
//! so that an output written outside this repository can run it too.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use mif_problem::ToProblem;
use mif_release_core::index::Index;
use mif_release_core::model::Model;
use mif_release_core::output::{Output, OutputFile, name_of, version_of};
use mif_release_core::release::Release;
use mif_release_core::text::json_bytes;
use mif_release_core::{Outputs, schema};
use serde_json::{Value, json};

/// The rules, in the order of the output contract.
pub const RULES: [&str; 7] = [
    "deterministic",
    "own-directory",
    "every-record",
    "carries-version",
    "passes-own-check",
    "documented",
    "fails-with-problem",
];

/// A version no fixture uses, so finding it in a file shows the file carries
/// the release version and not a number that happens to match.
const PROBE_VERSION: &str = "97.98.99";

/// What the kit found for one rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleResult {
    /// The rule's name in the kit.
    pub rule: &'static str,
    /// True when the output meets the rule.
    pub ok: bool,
    /// What was wrong, or empty.
    pub detail: String,
}

/// What the kit runs an output against.
#[derive(Debug, Clone, Copy)]
pub struct Kit<'a> {
    /// A release model, normally the fixture's.
    pub model: &'a Model,
    /// The output's section of the profile.
    pub mapping: &'a Value,
    /// The repository that holds the output's reference page, the fixture
    /// profile, and the committed expected result.
    pub repository: &'a Path,
}

/// The names of the rules an output does not meet.
pub fn unmet(results: &[RuleResult]) -> Vec<&'static str> {
    results
        .iter()
        .filter(|result| !result.ok)
        .map(|result| result.rule)
        .collect()
}

/// One rule as a function: `Ok` when the output meets it, or what is wrong.
type Check = fn(&dyn Output, &Kit<'_>) -> Result<(), String>;

/// Holds `output` to the seven rules. Returns one result for each rule, in
/// the order of [`RULES`].
pub fn run(output: &dyn Output, kit: &Kit<'_>) -> Vec<RuleResult> {
    let checks: [Check; 7] = [
        deterministic,
        own_directory,
        every_record,
        carries_version,
        passes_own_check,
        documented,
        fails_with_problem,
    ];
    RULES
        .iter()
        .zip(checks)
        .map(|(rule, check)| {
            let outcome = check(output, kit);
            RuleResult {
                rule,
                ok: outcome.is_ok(),
                detail: outcome.err().unwrap_or_default(),
            }
        })
        .collect()
}

fn emit(output: &dyn Output, kit: &Kit<'_>) -> Result<Vec<OutputFile>, String> {
    output
        .emit(kit.model, kit.mapping)
        .map_err(|error| format!("it failed on the model it was given: {error}"))
}

fn deterministic(output: &dyn Output, kit: &Kit<'_>) -> Result<(), String> {
    let (first, second) = (emit(output, kit)?, emit(output, kit)?);
    if first == second {
        Ok(())
    } else {
        Err("two runs on the same model gave different bytes".to_owned())
    }
}

/// True when `path` matches a pattern of the descriptor: `*` and each
/// placeholder in braces match within one path segment.
fn matches(pattern: &str, path: &str) -> bool {
    let (pattern_parts, path_parts): (Vec<&str>, Vec<&str>) =
        (pattern.split('/').collect(), path.split('/').collect());
    pattern_parts.len() == path_parts.len()
        && pattern_parts
            .iter()
            .zip(&path_parts)
            .all(|(pattern, segment)| segment_matches(pattern, segment))
}

fn segment_matches(pattern: &str, segment: &str) -> bool {
    let mut literals = Vec::new();
    let mut rest = pattern;
    while let Some(start) = rest.find(['*', '{']) {
        literals.push(&rest[..start]);
        rest = if rest[start..].starts_with('*') {
            &rest[start + 1..]
        } else {
            rest[start..]
                .find('}')
                .map_or("", |end| &rest[start + end + 1..])
        };
    }
    literals.push(rest);
    if literals.len() == 1 {
        return pattern == segment;
    }
    let (first, last) = (literals[0], literals[literals.len() - 1]);
    let mut at = first.len();
    segment.starts_with(first)
        && segment.len() >= first.len() + last.len()
        && segment.ends_with(last)
        && literals[1..literals.len() - 1].iter().all(|literal| {
            segment[at..].find(literal).is_some_and(|found| {
                at += found + literal.len();
                true
            })
        })
}

fn own_directory(output: &dyn Output, kit: &Kit<'_>) -> Result<(), String> {
    let descriptor = output.descriptor();
    let patterns: Vec<(&str, &str)> = descriptor["writes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|write| Some((write["pattern"].as_str()?, write["mediaType"].as_str()?)))
        .collect();
    let files = emit(output, kit)?;
    if files.is_empty() {
        return Err("it wrote no file".to_owned());
    }
    let mut seen = BTreeSet::new();
    for file in &files {
        let inside = !file.path.starts_with('/')
            && !file.path.contains('\\')
            && file
                .path
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..");
        if !inside {
            return Err(format!(
                "'{}' is outside the output's own directory",
                file.path
            ));
        }
        if !seen.insert(&file.path) {
            return Err(format!("'{}' is written twice", file.path));
        }
        let declared = patterns.iter().any(|(pattern, media_type)| {
            matches(pattern, &file.path) && *media_type == file.media_type
        });
        if !declared {
            return Err(format!(
                "'{}' ({}) matches no pattern and media type the descriptor declares",
                file.path, file.media_type
            ));
        }
    }
    Ok(())
}

fn every_record(output: &dyn Output, kit: &Kit<'_>) -> Result<(), String> {
    let files = emit(output, kit)?;
    let texts: Vec<String> = files
        .iter()
        .map(|file| format!("{}\n{}", file.path, String::from_utf8_lossy(&file.bytes)))
        .collect();
    let missing: Vec<String> = output
        .selects(kit.model, kit.mapping)
        .into_iter()
        .filter(|key| !texts.iter().any(|text| text.contains(key.as_str())))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} selected record(s) do not appear by permanent key; the first is {}",
            missing.len(),
            missing[0]
        ))
    }
}

fn carries_version(output: &dyn Output, kit: &Kit<'_>) -> Result<(), String> {
    match output.descriptor().get("carriesVersion") {
        None => Err("the descriptor does not say where the release version is carried, or that the form has no place for one".to_owned()),
        Some(Value::Null) => Ok(()),
        Some(_) => {
            let mut model = kit.model.clone();
            PROBE_VERSION.clone_into(&mut model.identity.version);
            let files = output
                .emit(&model, kit.mapping)
                .map_err(|error| format!("it failed on the model it was given: {error}"))?;
            if files.iter().any(|file| String::from_utf8_lossy(&file.bytes).contains(PROBE_VERSION)) {
                Ok(())
            } else {
                Err("no file it wrote holds the release version".to_owned())
            }
        }
    }
}

/// A release that holds this output's files alone, with the index and the
/// part of the manifest an output's check may read.
fn release_of(output: &dyn Output, kit: &Kit<'_>, files: Vec<OutputFile>) -> Release {
    let name = name_of(output);
    let mut profile = kit.model.profile.clone();
    profile.outputs.retain(|key, _| *key == name);
    let index = Index::of(
        &profile,
        &kit.model.records,
        &kit.model.relationships,
        &kit.model.identity.version,
        &Outputs::new(),
    );
    let mut held: BTreeMap<String, Vec<u8>> = files
        .into_iter()
        .map(|file| (format!("{name}/{}", file.path), file.bytes))
        .collect();
    held.insert(
        "index.json".to_owned(),
        json_bytes(&serde_json::to_value(index).unwrap_or(Value::Null)),
    );
    Release {
        manifest: json!({
            "release": { "version": kit.model.identity.version },
            "outputs": [{ "name": name, "version": version_of(output) }],
        }),
        files: held,
        manifest_sha256: String::new(),
    }
}

fn passes_own_check(output: &dyn Output, kit: &Kit<'_>) -> Result<(), String> {
    let release = release_of(output, kit, emit(output, kit)?);
    let findings = output.verify(&release);
    findings.first().map_or(Ok(()), |first| {
        Err(format!(
            "its own check found {} thing(s); the first: {}",
            findings.len(),
            first.detail
        ))
    })
}

fn documented(output: &dyn Output, kit: &Kit<'_>) -> Result<(), String> {
    let descriptor = output.descriptor();
    schema::validate("output-descriptor.schema.json", &descriptor)
        .map_err(|error| format!("the descriptor is not valid: {error}"))?;
    let name = name_of(output);
    let page = descriptor["referencePage"].as_str().unwrap_or_default();
    if !kit.repository.join(page).is_file() {
        return Err(format!("the reference page {page} does not exist"));
    }
    let profile_path = kit.repository.join("fixtures/vault/release-profile.yaml");
    let in_profile = mif_release_core::profile::Profile::load(&profile_path)
        .is_ok_and(|profile| profile.outputs.contains_key(&name));
    if !in_profile {
        return Err(format!("the fixture profile has no section outputs.{name}"));
    }
    let expected = kit.repository.join("fixtures/expected/release").join(&name);
    let committed = std::fs::read_dir(&expected).is_ok_and(|mut entries| entries.next().is_some());
    if !committed {
        return Err(format!(
            "there is no committed expected result under fixtures/expected/release/{name}"
        ));
    }
    Ok(())
}

fn fails_with_problem(output: &dyn Output, kit: &Kit<'_>) -> Result<(), String> {
    output
        .emit(kit.model, &json!({}))
        .map_err(|error| format!("an empty mapping must take the defaults; it failed: {error}"))?;
    let name = name_of(output);
    match output.emit(kit.model, &json!({ "kitUnknownField": true })) {
        Ok(_) => Err(
            "a mapping with an unknown field was accepted; it must fail with a problem".to_owned(),
        ),
        Err(error) => {
            let problem = error.to_problem();
            if problem.detail.contains(&name) && problem.detail.contains("kitUnknownField") {
                Ok(())
            } else {
                Err(format!(
                    "the problem for a bad mapping does not name the output and the field: {}",
                    problem.detail
                ))
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_within_one_path_segment() {
        assert!(matches("records.jsonld", "records.jsonld"));
        assert!(matches("{type}.csv", "business-capability.csv"));
        assert!(matches(
            "tables/{type}.schema.json",
            "tables/constraint.schema.json"
        ));
        assert!(matches("*.schema.json", "manifest.schema.json"));
        assert!(matches(
            "{key}.md",
            "64a5548b-7f07-50bc-9878-81a825b97b9e.md"
        ));
        assert!(!matches("{type}.csv", "nested/constraint.csv"));
        assert!(!matches("*.schema.json", "tables/constraint.schema.json"));
        assert!(!matches("records.jsonld", "records.json"));
    }
}
