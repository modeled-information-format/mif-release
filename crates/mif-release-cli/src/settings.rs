//! The user's defaults: `$XDG_CONFIG_HOME/mif-release/config.toml`.
//!
//! The file sets defaults for the options that the command definitions mark
//! with `userDefault`, and nothing else. An option on the command line comes
//! before it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use clap::ArgMatches;
use clap::parser::ValueSource;
use mif_problem::ProblemDetails;
use mif_release_core::PROBLEM_TYPE_BASE_URI;
use serde_json::Value;
use toml::Table;

/// The file that holds the user's defaults, if the environment says where.
pub fn file() -> Option<PathBuf> {
    let variable = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    path(variable, std::env::home_dir().as_deref())
}

fn path(variable: Option<PathBuf>, home: Option<&Path>) -> Option<PathBuf> {
    variable
        // The XDG Base Directory Specification has a relative path ignored.
        .filter(|path| path.is_absolute())
        .or_else(|| Some(home?.join(".config")))
        .map(|base| base.join("mif-release").join("config.toml"))
}

/// The defaults that `file` sets, by the name of the option; none when there
/// is no such file.
pub fn read(
    definitions: &Value,
    file: &Path,
) -> Result<BTreeMap<String, String>, Box<ProblemDetails>> {
    let refuse = |reason: String| {
        Box::new(
            ProblemDetails::new(
                format!("{PROBLEM_TYPE_BASE_URI}/user-config-invalid/v1"),
                "user config invalid",
                400,
                format!("cannot use '{}': {reason}", file.display()),
                "urn:mif-release-cli:user-config-invalid",
            )
            .with_exit_code(4),
        )
    };
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(refuse(error.to_string())),
    };
    let table: Table = toml::from_str(&text).map_err(|error| refuse(error.to_string()))?;
    let folder = file.parent().unwrap_or_else(|| Path::new(""));
    let mut defaults = BTreeMap::new();
    for (name, value) in table {
        let Some(value) = value.as_str() else {
            return Err(refuse(format!("'{name}' must be a string")));
        };
        let mut options = options(definitions).filter(|o| o["userDefault"] == true);
        let Some(option) = options.find(|option| option["long"] == name.as_str()) else {
            return Err(refuse(format!("there is no setting '{name}'")));
        };
        let values = option["values"].as_array();
        if values.is_some_and(|values| !values.iter().any(|allowed| allowed == value)) {
            return Err(refuse(format!("'{value}' is not a value of '{name}'")));
        }
        // The other paths are relative to the source.
        let value = if name == "source" {
            absolute(folder, std::env::home_dir().as_deref(), value)
                .to_string_lossy()
                .into_owned()
        } else {
            value.to_owned()
        };
        defaults.insert(name, value);
    }
    Ok(defaults)
}

/// `path` relative to `folder`, or to `home` if it starts with `~`.
fn absolute(folder: &Path, home: Option<&Path>, path: &str) -> PathBuf {
    match (Path::new(path).strip_prefix("~"), home) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => folder.join(path),
    }
}

/// The options of the command `name` that a user may set the default of and
/// that `matches` did not get from the command line, the global ones included.
pub fn left_open(definitions: &Value, name: &str, matches: &ArgMatches) -> Vec<String> {
    let commands = definitions["commands"].as_array().into_iter().flatten();
    let command = commands.filter(|command| command["name"] == name);
    list(&definitions["globalOptions"])
        .chain(command.flat_map(|command| list(&command["options"])))
        .filter(|option| option["userDefault"] == true)
        .filter_map(|option| option["long"].as_str())
        .filter(|long| matches.value_source(long) != Some(ValueSource::CommandLine))
        .map(str::to_owned)
        .collect()
}

/// Every option of `definitions`, global or of a command.
fn options(definitions: &Value) -> impl Iterator<Item = &Value> {
    let commands = definitions["commands"].as_array().into_iter().flatten();
    list(&definitions["globalOptions"]).chain(commands.flat_map(|c| list(&c["options"])))
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_in_the_configuration_folder() {
        let home = Some(Path::new("/home/a"));
        let default = Path::new("/home/a/.config/mif-release/config.toml");
        assert_eq!(path(None, home).as_deref(), Some(default));
        assert_eq!(
            path(Some("relative".into()), home).as_deref(),
            Some(default)
        );
        assert_eq!(
            path(Some("/x".into()), home).as_deref(),
            Some(Path::new("/x/mif-release/config.toml"))
        );
        assert_eq!(path(None, None), None);
    }

    #[test]
    fn a_path_is_relative_to_the_folder_of_the_file_or_to_the_home_folder() {
        let (folder, home) = (Path::new("/c"), Some(Path::new("/home/a")));
        assert_eq!(absolute(folder, home, "v"), Path::new("/c/v"));
        assert_eq!(absolute(folder, home, "/v"), Path::new("/v"));
        assert_eq!(absolute(folder, home, "~/v"), Path::new("/home/a/v"));
    }
}
