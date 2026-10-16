#!/bin/sh
# Every fixture must be marked synthetic and must not look like real personal data.
set -eu

root="$(dirname "$0")/.."
status=0

for file in $(find "$root/fixtures" -type f -name '*.json' | sort); do
  if ! grep -q '"synthetic"' "$file"; then
    echo "not marked synthetic: $file" >&2
    status=1
  fi
  case "$(basename "$file")" in
    synthetic-*) ;;
    *) echo "fixture file name must start with synthetic-: $file" >&2; status=1 ;;
  esac
  # Phone numbers with a country code, long digit runs (national IDs) and e-mail addresses.
  if grep -Eq '\+[0-9]{8,}|[0-9]{10,}|[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}' "$file"; then
    echo "looks like real personal data: $file" >&2
    status=1
  fi
done

exit "$status"
