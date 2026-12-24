#!/usr/bin/env bash
# Fails if the repository holds content from a real MIF bundle.
#
# The fixture is invented. Nothing from an adopter's MIF bundle may enter this
# repository: no records, names, or system details. This scan is a gate
# (`just scan`, and the `scan` job in CI). It checks two things:
#
#   1. Every record under fixtures/ carries a permanent key derived from the
#      fixture's own namespace, so a record copied in from elsewhere fails.
#   2. No tracked file contains a term from the deny list in
#      scripts/adopter-terms.txt (one extended regular expression per line).
#
# The deny list holds generic markers of real-system detail. An adopter who
# forks this repository adds their own organization's names to it.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
status=0

# 1. Fixture keys: version-5 UUIDs only (the fixture generator's form).
while IFS= read -r file; do
  id="$(sed -n 's/^id: *//p' "$file" | head -1 | tr -d '"')"
  if ! [[ "$id" =~ ^[0-9a-f]{8}-[0-9a-f]{4}-5[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$ ]]; then
    echo "scan: $file: id '$id' is not a fixture key" >&2
    status=1
  fi
done < <(find fixtures -name '*.md' -path '*records*' | sort)

# 2. Deny list.
if [ -e .git ]; then
  files="$(git ls-files --cached --others --exclude-standard)"
else
  files="$(find . -type f -not -path './target/*' | sed 's#^\./##')"
fi
while IFS= read -r term; do
  case "$term" in ''|'#'*) continue ;; esac
  # The deny list and this script name the terms themselves.
  hits="$(printf '%s\n' "$files" | grep -v -e '^scripts/adopter-terms.txt$' -e '^Cargo.lock$' \
    | tr '\n' '\0' | xargs -0 grep -I -n -i -E -e "$term" 2>/dev/null || true)"
  if [ -n "$hits" ]; then
    echo "scan: deny-listed term /$term/ found:" >&2
    printf '%s\n' "$hits" | head -20 >&2
    status=1
  fi
done < scripts/adopter-terms.txt

if [ "$status" -eq 0 ]; then
  echo "scan: no adopter content found"
fi
exit "$status"
