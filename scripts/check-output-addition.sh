#!/usr/bin/env bash
# Fails if a change that adds an output touches a file outside the four
# places the output contract names, the output's own test file, and the
# generated expected result.
#
# usage: check-output-addition.sh NAME [BASE]
#   NAME  the new output's name
#   BASE  the commit to compare with (default: HEAD); uncommitted and
#         untracked files are always included
set -euo pipefail

name="${1:?usage: check-output-addition.sh NAME [BASE]}"
base="${2:-HEAD}"
cd "$(dirname "$0")/.."

changed="$( { git diff --name-only "$base"; git ls-files --others --exclude-standard; } | sort -u)"
outside=""
while IFS= read -r path; do
  [ -z "$path" ] && continue
  case "$path" in
    "crates/mif-release-emit/src/outputs/$name.rs") ;;
    "crates/mif-release-emit/src/outputs/mod.rs") ;;
    "fixtures/vault/release-profile.yaml") ;;
    "docs/reference/outputs/$name.md") ;;
    "crates/mif-release-emit/tests/$name.rs") ;;
    fixtures/expected/release/manifest.json | fixtures/expected/release/index.json) ;;
    "fixtures/expected/release/$name/"*) ;;
    *) outside="$outside$path"$'\n' ;;
  esac
done <<<"$changed"

for required in "crates/mif-release-emit/src/outputs/$name.rs" "docs/reference/outputs/$name.md"; do
  [ -f "$required" ] || { echo "missing: $required" >&2; exit 1; }
done
added="$(git diff "$base" -- crates/mif-release-emit/src/outputs/mod.rs | grep -c '^+[^+]' || true)"
removed="$(git diff "$base" -- crates/mif-release-emit/src/outputs/mod.rs | grep -c '^-[^-]' || true)"
if [ "$added" != "1" ] || [ "$removed" != "0" ]; then
  echo "outputs/mod.rs must gain exactly one line; it gained $added and lost $removed" >&2
  exit 1
fi
if [ -n "$outside" ]; then
  echo "adding the output '$name' touched files outside the four places:" >&2
  printf '%s' "$outside" >&2
  exit 1
fi
echo "adding the output '$name' touched only the four places and the expected result"
