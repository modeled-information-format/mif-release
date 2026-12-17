//! The `load` command: one verb of one loader, against a verified release.

use std::path::{Path, PathBuf};

use clap::ArgMatches;
use mif_problem::{ProblemDetails, ToProblem};
use mif_release_core::release::Release;
use mif_release_core::{CoreError, Outputs};
use mif_release_loader::{Env, LoadError, Loaders, Run};
use serde_json::{Value, json};

use crate::{Outcome, value};

/// The loaders this build holds. One line for each.
pub fn loaders() -> Loaders {
    Loaders::new()
        .with(Box::new(mif_release_loader::reference::Tables))
        .with(Box::new(mif_release_loader_opa::Opa))
        .with(Box::new(mif_release_loader_site::Site))
        .with(Box::new(mif_release_loader_kb::Kb::default()))
        .with(Box::new(
            mif_release_loader_retrieval_index::RetrievalIndex::<
                mif_release_loader_retrieval_index::LocalFile,
            >::default(),
        ))
}

fn usage(detail: String) -> Box<ProblemDetails> {
    Box::new(crate::usage_problem(detail))
}

/// Opens the release at `dir` after checking that it verifies. A loader is
/// never run on a release that does not.
fn verified(dir: &Path, outputs: &Outputs) -> Result<Release, CoreError> {
    let report = mif_release_core::verify(dir, outputs)?;
    if report["ok"] != true {
        return Err(CoreError::Refused {
            reason: "release-not-verified",
            detail: format!(
                "{} does not verify; run mif-release verify on it to see why",
                dir.display()
            ),
        });
    }
    Release::open(dir)
}

/// Runs the verb and returns the command's document and exit code.
pub fn run(matches: &ArgMatches, outputs: &Outputs) -> Result<Outcome, Box<ProblemDetails>> {
    let loaders = loaders();
    let name = value(matches, "LOADER").unwrap_or_default();
    let verb = value(matches, "VERB").unwrap_or_default();
    let Some(loader) = loaders.get(&name) else {
        let known: Vec<String> = loaders
            .iter()
            .map(|loader| loader.describe().loader.name)
            .collect();
        return Err(usage(format!(
            "there is no loader named {name}; this build holds {}",
            known.join(", ")
        )));
    };
    let description = loader.describe();
    let document = |document: Value, exit: u8| Outcome {
        document: json!({ "command": "load", "verb": verb, "document": document }),
        exit,
    };
    if verb == "describe" {
        return Ok(document(description.to_value(), 0));
    }
    let required = |option: &str| {
        value(matches, option).ok_or_else(|| usage(format!("load {name} {verb} needs --{option}")))
    };
    let (release, config) = (
        PathBuf::from(required("release")?),
        PathBuf::from(required("config")?),
    );
    let release = verified(&release, outputs).map_err(|error| Box::new(error.to_problem()))?;
    let failed = |error: LoadError| Box::new(error.to_problem());
    let config = mif_release_loader::read_config(&name, &config).map_err(failed)?;
    let env = Env::from_process(&description);
    let run = Run {
        release: &release,
        config: &config,
        env: &env,
    };
    match verb.as_str() {
        "plan" => Ok(document(loader.plan(&run).map_err(failed)?.to_value(), 0)),
        "apply" => {
            let result = loader.apply(&run).map_err(failed)?;
            Ok(document(result.to_value(), u8::from(!result.ok)))
        },
        _ => {
            let drift = loader.drift(&run).map_err(failed)?;
            Ok(document(drift.to_value(), u8::from(!drift.in_sync)))
        },
    }
}
