//! The user's defaults: `$XDG_CONFIG_HOME/mif-release/config.toml`.
//!
//! The file sets defaults for the options that the command definitions mark
//! with `userDefault`, and nothing else. An option on the command line comes
//! before it.

use std::path::{Path, PathBuf};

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

/// Puts the defaults that `file` sets into `definitions`.
pub fn apply(definitions: &mut Value, file: &Path) -> Result<(), Box<ProblemDetails>> {
    let refuse = |reason: String| {
        Box::new(
            ProblemDetails::new(
                format!("{PROBLEM_TYPE_BASE_URI}/user-config-invalid/v1"),
                "Invalid user configuration",
                400,
                format!("cannot use '{}': {reason}", file.display()),
                "urn:mif-release-cli:user-config-invalid",
            )
            .with_exit_code(4),
        )
    };
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(refuse(error.to_string())),
    };
    let settings: Table = toml::from_str(&text).map_err(|error| refuse(error.to_string()))?;
    let folder = file.parent().unwrap_or_else(|| Path::new(""));
    for (name, value) in &settings {
        let Some(value) = value.as_str() else {
            return Err(refuse(format!("'{name}' must be a string")));
        };
        let mut known = false;
        for option in options(definitions).filter(|option| option["long"] == name.as_str()) {
            if option["userDefault"] != true {
                continue;
            }
            known = true;
            let values = option["values"].as_array();
            if values.is_some_and(|values| !values.iter().any(|allowed| allowed == value)) {
                return Err(refuse(format!("'{value}' is not a value of '{name}'")));
            }
            // The other paths are relative to the source.
            option["default"] = if name == "source" {
                folder.join(value).to_string_lossy().into()
            } else {
                value.into()
            };
        }
        if !known {
            return Err(refuse(format!("there is no setting '{name}'")));
        }
    }
    Ok(())
}

/// Every option of `definitions`, global or of a command.
fn options(definitions: &mut Value) -> impl Iterator<Item = &mut Value> {
    let mut lists = Vec::new();
    if let Some(definitions) = definitions.as_object_mut() {
        for (name, part) in definitions {
            match name.as_str() {
                "globalOptions" => lists.push(part),
                "commands" => lists.extend(
                    part.as_array_mut()
                        .into_iter()
                        .flatten()
                        .filter_map(|command| command.get_mut("options")),
                ),
                _ => {},
            }
        }
    }
    lists.into_iter().filter_map(Value::as_array_mut).flatten()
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
}
