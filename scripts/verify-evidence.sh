#!/bin/sh
# Check the shape of one releases/<name>/ directory.
# Usage: verify-evidence.sh <directory>
set -eu

if [ "$#" -ne 1 ]; then
  echo "usage: verify-evidence.sh <directory>" >&2
  exit 2
fi
dir="$1"
status=0

for file in evidence.md SHA256SUMS test-report.md; do
  if [ ! -s "$dir/$file" ]; then
    echo "missing or empty: $dir/$file" >&2
    status=1
  fi
done

# A collected release is not complete while approval or test results are placeholders.
for file in evidence.md test-report.md; do
  if [ -s "$dir/$file" ] && grep -Eiq '(^|[[:space:]:-])pending([[:space:]]|$)' "$dir/$file"; then
    echo "placeholder pending value found: $dir/$file" >&2
    status=1
  fi
done

if [ -s "$dir/SHA256SUMS" ] && grep -Evq '^[0-9a-f]{64}  [^ ]' "$dir/SHA256SUMS"; then
  echo "SHA256SUMS has a line that is not '<sha256>  <file>'" >&2
  status=1
fi

if [ -e "$dir/sbom.cdx.json" ]; then
  if [ "$(jq -r '.bomFormat // empty' "$dir/sbom.cdx.json")" != "CycloneDX" ]; then
    echo "sbom.cdx.json is not a CycloneDX document" >&2
    status=1
  fi
fi

if [ -e "$dir/provenance.intoto.jsonl" ]; then
  if ! jq -e . "$dir/provenance.intoto.jsonl" >/dev/null 2>&1; then
    echo "provenance.intoto.jsonl is not valid JSON lines" >&2
    status=1
  fi
fi

if [ "$status" -eq 0 ]; then
  echo "evidence shape ok: $dir"
fi
exit "$status"
