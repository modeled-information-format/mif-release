# mif-release task runner. `just check` is the full local gate and matches CI.
set shell := ["bash", "-euo", "pipefail", "-c"]

# List recipes
default:
    @just --list

# Full gate: format, lints, tests, documentation build, dependency checks, content scan
check: fmt-check lint test doc-build deny scan

build:
    cargo build --workspace

build-release:
    cargo build --workspace --release

test:
    cargo test --workspace --all-features

# Run one test by name
test-single NAME:
    cargo test --workspace --all-features {{NAME}}

# Run only the interface conformance tests, listed by interface
conformance:
    cargo test --workspace --all-features interface_

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

doc-build:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features

deny:
    cargo deny check

# The MSRV gate
msrv:
    cargo +1.95 check --workspace --all-features

# Fail if the repository holds content from a real MIF bundle (see scripts/scan-adopter-content.sh)
scan:
    bash scripts/scan-adopter-content.sh

# Fetch the ArchiMate exchange schema the tests validate against (not kept in the repository)
fetch-xsd:
    bash scripts/fetch-archimate-xsd.sh

# Fail if adding the output NAME touched a file outside the four places
check-output NAME BASE="HEAD":
    bash scripts/check-output-addition.sh {{NAME}} {{BASE}}

# Run the demonstration: each command on the fixture, with the tool's own output
demo:
    bash scripts/demo.sh

# Run the adopter release workflow's steps on this machine, without attestation or publishing
adopter-dry-run:
    bash scripts/adopter-dry-run.sh

# Print the evidence for each first-build measure
acceptance:
    bash scripts/acceptance.sh
