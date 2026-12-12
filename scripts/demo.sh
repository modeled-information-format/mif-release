#!/usr/bin/env bash
# A demonstration of mif-release on the invented fixture vault. It copies the
# fixture into a temporary git repository, then runs each command as an
# adopter would and prints what the tool prints. Nothing outside the
# temporary directory is written.
#
# usage: scripts/demo.sh
set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cargo build --quiet --manifest-path "$root/Cargo.toml" -p mif-release-cli || exit 1
bin="$root/target/debug/mif-release"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
vault="$work/vault"
cp -R "$root/fixtures/vault" "$vault"
git_() { git -C "$vault" -c user.name=demo -c user.email=demo@example.invalid -c commit.gpgsign=false -c tag.gpgsign=false "$@"; }
git_ init --quiet
git_ add -A
git_ commit --quiet -m "the fixture vault"

step() { printf '\n==== %s\n' "$1"; }
run() { printf '$ mif-release %s\n' "$(printf '%s ' "$@" | sed "s|$work|.|g")"; "$bin" "$@" 2>&1 | sed "s|$work|.|g"; printf '[exit %s]\n' "${PIPESTATUS[0]}"; }

step "1. check: the vault meets the source contract"
run check --source "$vault" --format pretty

step "2. diff: no release tag yet, so this is the first release"
run diff --source "$vault" --format pretty

step "3. build release 0.1.0"
run build --source "$vault" --version 0.1.0 --out "$work/releases/0.1.0" --format pretty
printf 'files by output:\n'
(cd "$work/releases/0.1.0" && find . -type f | sed 's|^\./||' | awk -F/ '{ if (NF == 1) print "  (root) " $1; else count[$1]++ } END { for (name in count) print "  " name "/ " count[name] " files" }' | sort)

step "4. verify the release"
run verify "$work/releases/0.1.0" --format pretty

step "5. build it again elsewhere: the bytes are identical"
"$bin" build --source "$vault" --version 0.1.0 --out "$work/again" --format json >/dev/null 2>&1
if diff -r "$work/releases/0.1.0" "$work/again" >/dev/null; then echo "identical: yes"; else echo "identical: NO"; fi
git_ tag v0.1.0

step "6. tamper with one file: verify catches it"
cp -R "$work/releases/0.1.0" "$work/tampered"
printf 'x' >> "$work/tampered/policy/data.json"
run verify "$work/tampered" --format pretty

step "7. change the vault: the crew rest constraint goes from hard to firm"
file="$vault/records/constraints/crew-rest.md"
sed -i.bak 's/^  hardness: hard/  hardness: firm/' "$file" && rm -f "$file.bak"
git_ commit --quiet -am "soften one constraint"
run diff --source "$vault" --format pretty

step "8. a version lower than diff allows is refused"
run build --source "$vault" --version 0.1.1 --out "$work/releases/0.1.1"

step "9. the version diff allows is built, with the change list inside"
run build --source "$vault" --version 0.2.0 --out "$work/releases/0.2.0" --format pretty
cat "$work/releases/0.2.0/CHANGES.md"
run verify "$work/releases/0.2.0" --format pretty
git_ tag v0.2.0

step "10. delete a record: the release is refused at any version"
git_ rm --quiet records/constraints/fog-signal.md
git_ commit --quiet -m "delete a record"
run diff --source "$vault" --format pretty
run build --source "$vault" --version 9.0.0 --out "$work/releases/9.0.0"

step "11. load: not written yet"
run load opa plan --release "$work/releases/0.2.0"
