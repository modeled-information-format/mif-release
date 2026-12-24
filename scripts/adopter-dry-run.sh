#!/usr/bin/env bash
# Runs the steps of the adopter release workflow
# (.github/workflows/adopter-release.yml) on this machine, on a copy of the
# fixture MIF bundle, for two tags in a row. It leaves out what only GitHub can
# do: attesting the archive, verifying the attestation, and publishing.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cargo build --quiet --manifest-path "$root/Cargo.toml" -p mif-release-cli
tool="$root/target/debug/mif-release"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
# Not the settings of whoever runs this.
export XDG_CONFIG_HOME="$work/config"

cp -R "$root/fixtures/vault" "$work/vault"
git -C "$work/vault" init --quiet --initial-branch main
git_() { git -C "$work/vault" -c user.name=fixture -c user.email=fixture@example.invalid "$@"; }
git_ add -A && git_ commit --quiet -m "the fixture vault"

release() { # version, previous archive or empty
  local version="$1" previous="$2" args
  echo "== tag v$version"
  git_ tag "v$version"
  "$tool" check --source "$work/vault" --format pretty
  args=(--source "$work/vault" --version "$version" --out "$work/release-$version")
  if [[ -n "$previous" ]]; then
    mkdir -p "$work/previous-$version"
    tar -xzf "$previous" -C "$work/previous-$version"
    "$tool" verify "$work/previous-$version" --format pretty
    args+=(--previous "$work/previous-$version")
  fi
  "$tool" build "${args[@]}" --format pretty
  tar -czf "$work/fixture-$version.tar.gz" -C "$work/release-$version" .
  # The verify job starts from the archive alone.
  mkdir -p "$work/verify-$version"
  tar -xzf "$work/fixture-$version.tar.gz" -C "$work/verify-$version"
  "$tool" verify "$work/verify-$version" --format pretty
  sed -n 1,8p "$work/verify-$version/CHANGES.md"
}

release 0.1.0 ""
# A change between the tags: one record is renamed.
perl -pi -e 's/Berth Upkeep/Berth Care/g' "$work/vault/records/capabilities/berth-upkeep.md"
git_ add -A && git_ commit --quiet -m "rename a record"
release 0.2.0 "$work/fixture-0.1.0.tar.gz"
echo "== dry run complete: two releases built, packed, unpacked, and verified"
