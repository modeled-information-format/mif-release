//! Interface conformance test for the command line.
//!
//! Written before the code. It fails until the binary's `describe` command
//! prints the seven interfaces as the command line interface defines.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::Command;

use serde_json::Value;

#[test]
fn interface_command_line_describe_prints_the_seven_interfaces() {
    let output = Command::new(env!("CARGO_BIN_EXE_mif-release"))
        .args(["describe", "--format", "json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "interface command-line 0.1.0: describe must exit 0; it exited {:?} with {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    mif_release_core::schema::validate("cli-output.schema.json", &document).unwrap();
    assert_eq!(document["interfaces"].as_array().unwrap().len(), 7);
}
