#!/bin/sh
set -eu

root=$(CDPATH=; cd -- "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

write_evidence() {
    dir="$1"
    approval="$2"
    report_status="$3"
    mkdir -p "$dir"
    cat > "$dir/evidence.md" <<EOF
# Release evidence: zarishhealth/example v1.0.0

| Field | Value |
| --- | --- |
| Repository | zarishhealth/example |
| Tag | v1.0.0 |
| Commit | 0123456789abcdef0123456789abcdef01234567 |
| Published (UTC) | 2026-12-08T12:00:00Z |
| Collected (UTC) | 2026-12-08T12:05:00Z |
| Approved by | $approval |
| Missing evidence | none |
EOF
    printf '%s  artifact.tar\n' '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef' > "$dir/SHA256SUMS"
    cat > "$dir/test-report.md" <<EOF
# Test report: example v1.0.0

- naming-lint: $report_status
- conformance: $report_status
- end-to-end: $report_status
EOF
}

write_evidence "$tmp/pending" 'pending review' pending
if "$root/scripts/verify-evidence.sh" "$tmp/pending" >/dev/null 2>&1; then
    echo 'expected pending evidence to be rejected' >&2
    exit 1
fi

write_evidence "$tmp/complete" 'release-owner' 'passed (run 123)'
"$root/scripts/verify-evidence.sh" "$tmp/complete" >/dev/null

echo 'verify-evidence regression tests passed'
