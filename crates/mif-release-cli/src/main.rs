//! The `mif-release` binary.
//!
//! The commands are defined, as data, in `cli-commands.json` and documented
//! in `docs/reference/command-line.md`. None is implemented at this stage of
//! the build: every invocation reports a problem details document and exits
//! with the documented code for an internal fault.
#![allow(clippy::print_stderr)]

use std::process::ExitCode;

use mif_problem::ToProblem;
use mif_release_core::CoreError;

fn main() -> ExitCode {
    let error = CoreError::NotImplemented {
        interface: "command-line",
        what: "the commands",
    };
    let problem = error.to_problem();
    eprintln!("{}", problem.to_json());
    ExitCode::from(problem.exit_code.unwrap_or(70))
}
