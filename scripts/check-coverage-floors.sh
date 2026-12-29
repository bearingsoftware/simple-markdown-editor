#!/usr/bin/env bash
# Fails when a coverage figure in status.json is under its floor in coverage-floors.json (MDEDIT-233).
#
# Usage: scripts/check-coverage-floors.sh <status.json> <coverage-floors.json>
#
# Every floor is checked and every breach printed before the exit. build-status.sh prints the figures
# too, but it does not check the floors, so the status board reports a breach rather than failing.

set -euo pipefail

status="${1:?usage: check-coverage-floors.sh <status.json> <coverage-floors.json>}"
floors="${2:?usage: check-coverage-floors.sh <status.json> <coverage-floors.json>}"

for file in "$status" "$floors"; do
  if [ ! -f "$file" ]; then
    echo "error: $file is missing" >&2
    exit 1
  fi
done

if ! jq -e '.unit | type == "object" and length > 0' "$floors" >/dev/null; then
  echo "error: $floors has no unit floors" >&2
  exit 1
fi
if ! jq -e '[.unit[] | type == "number" and . > 0] | all' "$floors" >/dev/null; then
  echo "error: a floor in $floors is not a positive number" >&2
  exit 1
fi

# The whole check runs in jq: a Windows jq prints CRLF, which a shell loop would read as part of a name.
# "merged" is the whole-workspace figure; every other name is a crate shard.
report="$(jq -r --slurpfile s "$status" --arg status "$status" '
  .unit | to_entries[]
  | (if .key == "merged" then $s[0].coverage.unit.merged else $s[0].coverage.unit.shards[.key] end) as $actual
  | if $actual == null then "error: \($status) has no figure for \(.key)"
    elif .value > $actual then "\(.key) \($actual)% under \(.value)%"
    else empty end
' "$floors")"

if [ -n "$report" ]; then
  echo "$report" >&2
  exit 1
fi
echo "coverage floors met"
