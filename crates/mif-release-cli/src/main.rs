//! The `mif-release` command line.
//!
//! The commands, their options, and the exit codes are defined as data in
//! `cli-commands.json`, which is also the source of the reference page. The
//! argument parser is built from that data, so the two cannot drift.

use std::collections::BTreeMap;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Arg, ArgMatches, Command};
use mif_problem::{OutputFormat, ProblemDetails, ToProblem};
use mif_release_core::{BuildRequest, CoreError, Outputs, PROBLEM_TYPE_BASE_URI, Previous, Source};
use serde_json::{Map, Value, json};

mod load;
mod pretty;
mod settings;

/// The parser, built from the command definitions and the user's defaults.
fn parser(definitions: &Value, defaults: &BTreeMap<String, String>) -> Command {
    let text = |value: &Value, field: &str| value[field].as_str().unwrap_or_default().to_owned();
    let option = |definition: &Value| {
        let mut arg = Arg::new(text(definition, "long"))
            .long(text(definition, "long"))
            .value_name(text(definition, "value"))
            .help(text(definition, "help"))
            .required(definition["required"] == true);
        let default = defaults
            .get(&text(definition, "long"))
            .filter(|_| definition["userDefault"] == true)
            .map(String::as_str);
        if let Some(default) = default.or_else(|| definition["default"].as_str()) {
            arg = arg.default_value(default.to_owned());
        }
        if let Some(values) = definition["values"].as_array() {
            let values: Vec<String> = values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            arg = arg.value_parser(values);
        }
        arg
    };
    let list = |value: &Value, field: &str| value[field].as_array().cloned().unwrap_or_default();
    let mut command = Command::new(text(definitions, "binary"))
        .version(env!("CARGO_PKG_VERSION"))
        .about("Turns a vault of typed MIF records into numbered, immutable, verifiable releases.")
        .subcommand_required(true)
        .arg_required_else_help(true);
    for definition in list(definitions, "globalOptions") {
        command = command.arg(option(&definition).global(true));
    }
    for definition in list(definitions, "commands") {
        let mut subcommand =
            Command::new(text(&definition, "name")).about(text(&definition, "summary"));
        for positional in list(&definition, "positionals") {
            let mut arg = Arg::new(text(&positional, "name"))
                .help(text(&positional, "help"))
                .required(true);
            if let Some(values) = positional["values"].as_array() {
                let values: Vec<String> = values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                arg = arg.value_parser(values);
            }
            subcommand = subcommand.arg(arg);
        }
        for definition in list(&definition, "options") {
            subcommand = subcommand.arg(option(&definition));
        }
        command = command.subcommand(subcommand);
    }
    command
}

fn value(matches: &ArgMatches, name: &str) -> Option<String> {
    matches.try_get_one::<String>(name).ok().flatten().cloned()
}

fn source(matches: &ArgMatches) -> Source {
    let path = |name: &str, default: &str| {
        PathBuf::from(value(matches, name).unwrap_or_else(|| default.to_owned()))
    };
    Source {
        root: path("source", "."),
        profile: path("profile", "release-profile.yaml"),
        consumers: path("consumers", "consumers.yaml"),
    }
}

fn previous(matches: &ArgMatches) -> Previous {
    value(matches, "previous").map_or(Previous::NewestTag, |dir| {
        Previous::Directory(PathBuf::from(dir))
    })
}

/// What a command did: the document it prints and the code it exits with.
struct Outcome {
    document: Value,
    exit: u8,
}

fn with_command(name: &str, document: Value) -> Value {
    let mut whole = json!({ "command": name });
    if let (Some(whole), Value::Object(rest)) = (whole.as_object_mut(), document) {
        whole.extend(rest);
    }
    whole
}

fn run(name: &str, matches: &ArgMatches, outputs: &Outputs) -> Result<Outcome, CoreError> {
    let findings_exit = |document: &Value| u8::from(document["ok"] != true);
    match name {
        "check" => {
            let document = mif_release_core::check(&source(matches), outputs)?;
            Ok(Outcome {
                exit: findings_exit(&document),
                document: with_command(name, document),
            })
        },
        "diff" => {
            let changes = mif_release_core::diff(&source(matches), &previous(matches), outputs)?;
            let refused = changes["refusals"]
                .as_array()
                .is_some_and(|refusals| !refusals.is_empty());
            Ok(Outcome {
                exit: if refused { 3 } else { 0 },
                document: json!({ "command": name, "changes": changes }),
            })
        },
        "build" => {
            let request = BuildRequest {
                source: source(matches),
                version: value(matches, "version").unwrap_or_default(),
                out: PathBuf::from(value(matches, "out").unwrap_or_default()),
                previous: previous(matches),
                identity: None,
            };
            let document = mif_release_core::build(&request, outputs)?;
            Ok(Outcome {
                exit: 0,
                document: with_command(name, document),
            })
        },
        "verify" => {
            let release = PathBuf::from(value(matches, "RELEASE").unwrap_or_default());
            let document = mif_release_core::verify(&release, outputs)?;
            Ok(Outcome {
                exit: findings_exit(&document),
                document: with_command(name, document),
            })
        },
        "describe" => {
            let interfaces: Vec<Value> = mif_release_core::interfaces::interfaces()?
                .into_iter()
                .map(|interface| json!({ "name": interface.name, "version": interface.version }))
                .collect();
            Ok(Outcome {
                exit: 0,
                document: json!({
                    "command": name,
                    "tool": { "name": "mif-release", "version": env!("CARGO_PKG_VERSION") },
                    "interfaces": interfaces,
                    "outputs": outputs.descriptors(),
                    "loaders": load::loaders().descriptions(),
                }),
            })
        },
        _ => Err(CoreError::NotImplemented {
            interface: "command-line",
            what: "this command",
        }),
    }
}

fn usage_problem(detail: String) -> ProblemDetails {
    ProblemDetails::new(
        format!("{PROBLEM_TYPE_BASE_URI}/usage/v1"),
        "usage",
        400,
        detail,
        "urn:mif-release-cli:usage",
    )
    .with_exit_code(2)
}

fn fail(problem: &ProblemDetails) -> ExitCode {
    // If standard error is closed there is nowhere left to report to.
    let _ = writeln!(std::io::stderr().lock(), "{}", problem.to_json_pretty());
    ExitCode::from(problem.exit_code.unwrap_or(70))
}

fn main() -> ExitCode {
    let definitions: Value = match serde_json::from_str(mif_release_core::schema::CLI_COMMANDS) {
        Ok(definitions) => definitions,
        Err(error) => {
            return fail(
                &usage_problem(format!("the command definitions are unusable: {error}"))
                    .with_exit_code(70),
            );
        },
    };
    let read = settings::file().map(|file| settings::read(&definitions, &file));
    // A file that cannot be used matters only to a command that needs it.
    let (defaults, unusable) = match read.transpose() {
        Ok(defaults) => (defaults.unwrap_or_default(), None),
        Err(problem) => (BTreeMap::new(), Some(problem)),
    };
    let matches = match parser(&definitions, &defaults).try_get_matches() {
        Ok(matches) => matches,
        Err(error) if !error.use_stderr() => {
            // Help and version are answers, not errors.
            let _ = write!(std::io::stdout().lock(), "{}", error.render());
            return ExitCode::SUCCESS;
        },
        Err(error) => return fail(&usage_problem(error.render().to_string().trim().to_owned())),
    };
    let Some((name, arguments)) = matches.subcommand() else {
        return fail(&usage_problem("no command was given".to_owned()));
    };
    let left_open = settings::left_open(&definitions, name, arguments);
    if let Some(problem) = unusable.filter(|_| !left_open.is_empty()) {
        return fail(&problem);
    }
    let format = OutputFormat::select(
        value(arguments, "format").as_deref(),
        std::io::stdout().is_terminal(),
    );
    let outputs = mif_release_emit::registry();
    let outcome = if name == "load" {
        load::run(arguments, &outputs)
    } else {
        run(name, arguments, &outputs).map_err(|error| Box::new(error.to_problem()))
    };
    match outcome {
        Ok(mut outcome) => {
            let used: Map<String, Value> = defaults
                .into_iter()
                .filter(|(option, _)| option != "format" && left_open.contains(option))
                .map(|(option, value)| (option, value.into()))
                .collect();
            if !used.is_empty() {
                outcome.document["userDefaults"] = used.into();
            }
            let text = if matches!(format, OutputFormat::Json) {
                serde_json::to_string_pretty(&outcome.document).unwrap_or_default()
            } else {
                pretty::render(&outcome.document)
            };
            let _ = writeln!(std::io::stdout().lock(), "{}", text.trim_end());
            ExitCode::from(outcome.exit)
        },
        Err(problem) => fail(&problem),
    }
}
