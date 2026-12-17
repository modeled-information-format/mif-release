#!/usr/bin/env bash
# Prints the evidence for each measure the first build must meet, from the
# tool's own tests and commands. It runs on this machine only: the measures
# that need a second machine or a published release say so.
set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
work="$(mktemp -d)"
trap 'git worktree remove --force "$work/added" >/dev/null 2>&1; rm -rf "$work"' EXIT
# Not the settings of whoever runs this.
export XDG_CONFIG_HOME="$work/config"
fails=0
measure() { printf '\n==== %s\n' "$1"; }
verdict() { if [[ "$1" -eq 0 ]]; then echo "RESULT: met here"; else echo "RESULT: NOT MET"; fails=$((fails + 1)); fi; }
tests() { cargo test --workspace -- "$@" 2>/dev/null | grep -E '^test .* \.\.\. (ok|FAILED)$'; }

cargo build --quiet -p mif-release-cli || exit 1
tool="$root/target/debug/mif-release"

measure "1. Every interface is held to its document"
"$tool" describe --format json | python3 -c 'import json,sys; [print("  ", i["name"], i["version"]) for i in json.load(sys.stdin)["interfaces"]]'
out="$(tests interface_)"; echo "$out"
! echo "$out" | grep -q FAILED && [[ "$(echo "$out" | grep -c '^test interface_.*ok$')" -ge 7 ]]; verdict $?

measure "2. Releases are reproducible (two builds on this machine; a second machine needs CI)"
cp -R fixtures/vault "$work/vault"
git -C "$work/vault" init --quiet --initial-branch main
git -C "$work/vault" -c user.name=fixture -c user.email=fixture@example.invalid add -A
git -C "$work/vault" -c user.name=fixture -c user.email=fixture@example.invalid commit --quiet -m fixture
a="$("$tool" build --source "$work/vault" --version 0.1.0 --out "$work/a" --format json | python3 -c 'import json,sys; print(json.load(sys.stdin)["manifestSha256"])')"
b="$("$tool" build --source "$work/vault" --version 0.1.0 --out "$work/b" --format json | python3 -c 'import json,sys; print(json.load(sys.stdin)["manifestSha256"])')"
echo "   first build   $a"; echo "   second build  $b"
[[ -n "$a" && "$a" == "$b" ]] && diff -r "$work/a" "$work/b" >/dev/null; verdict $?

measure "3. Releases are verifiable by a consumer (the committed fixture release; no vault release is published yet)"
"$tool" verify fixtures/expected/release --format pretty; verdict $?

measure "4. Adding an output stays inside the contract (the change that added the knowledge output)"
git worktree add --quiet --detach "$work/added" e729170 && (cd "$work/added" && bash scripts/check-output-addition.sh knowledge e729170~1 2>&1 | tail -4); verdict $?

measure "5 and 6. The guides are sufficient"
echo "   Evidence is the fresh-session logs and the corrections, kept outside the repository."
echo "   The procedure to repeat them: docs/how-to/run-the-guide-checks.md"
git log --oneline -- docs/how-to/add-an-output.md docs/how-to/write-a-loader.md | sed 's/^/   /'

measure "7. Loaders leave no drift (rule 'idempotent' of the kit, for each loader)"
out="$(tests passes_the_kit)"; echo "$out"
! echo "$out" | grep -q FAILED && [[ "$(echo "$out" | grep -c 'loader_passes_the_kit.*ok$')" -ge 4 ]]; verdict $?
printf 'directory: %s\n' "$work/target" > "$work/tables.yaml"
for verb in apply apply drift; do "$tool" load tables "$verb" --release fixtures/expected/release --config "$work/tables.yaml" --format pretty | head -1; done

measure "8. Breaking changes are caught (the fixture history, every step)"
out="$(tests the_fixture_history)"; echo "$out"; ! echo "$out" | grep -q FAILED && echo "$out" | grep -q ' ok$'; verdict $?
grep -c '^  - step:' fixtures/history/steps.yaml | sed 's/^/   steps in the history: /'

measure "9. No adopter content"
bash scripts/scan-adopter-content.sh; verdict $?

printf '\n==== %s measure(s) not met here\n' "$fails"
exit "$fails"
