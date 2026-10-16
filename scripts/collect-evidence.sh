#!/bin/sh
# Collect release evidence for one release of one org repository.
# Usage: collect-evidence.sh <repository> <tag>
# Needs: gh (authenticated), jq, sha256sum. Writes releases/<repository>-<tag>/.
set -eu

if [ "$#" -ne 2 ]; then
  echo "usage: collect-evidence.sh <repository> <tag>" >&2
  exit 2
fi
repository="$1"
tag="$2"
here="$(dirname "$0")"
name="$("$here/evidence-dir-name.sh" "$repository" "$tag")"
dir="$here/../releases/$name"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

if [ -e "$dir" ]; then
  echo "releases/$name already exists; evidence is append-only" >&2
  exit 1
fi

gh release download "$tag" --repo "zarishhealth/$repository" --dir "$work"

mkdir -p "$dir"
commit="$(gh api "repos/zarishhealth/$repository/commits/$tag" --jq .sha)"
published="$(gh release view "$tag" --repo "zarishhealth/$repository" --json publishedAt --jq .publishedAt)"

# Checksums of every downloaded asset except the evidence files themselves.
(
  cd "$work"
  find . -maxdepth 1 -type f ! -name 'SHA256SUMS*' ! -name '*.cdx.json' ! -name '*.intoto.jsonl' \
    | sed 's|^\./||' | sort | xargs -r sha256sum
) > "$dir/SHA256SUMS"

missing=""
sbom="$(find "$work" -maxdepth 1 -name '*.cdx.json' | head -n 1)"
if [ -n "$sbom" ]; then cp "$sbom" "$dir/sbom.cdx.json"; else missing="$missing sbom.cdx.json"; fi
prov="$(find "$work" -maxdepth 1 -name '*.intoto.jsonl' | head -n 1)"
if [ -n "$prov" ]; then cp "$prov" "$dir/provenance.intoto.jsonl"; else missing="$missing provenance.intoto.jsonl"; fi

cat > "$dir/evidence.md" <<DOC
# Release evidence: $repository $tag

| Field | Value |
| --- | --- |
| Repository | zarishhealth/$repository |
| Tag | $tag |
| Commit | $commit |
| Published (UTC) | $published |
| Collected (UTC) | $(date -u +%Y-%m-%dT%H:%M:%SZ) |
| Approved by | pending review |
| Missing evidence |${missing:- none} |
DOC

cat > "$dir/test-report.md" <<DOC
# Test report: $repository $tag

Fill in from the CI runs for this commit:

- naming-lint: pending
- conformance: pending
- end-to-end: pending
DOC

echo "wrote releases/$name"
