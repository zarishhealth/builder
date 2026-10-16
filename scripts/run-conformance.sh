#!/bin/sh
# Run zarish-conformance against ZARISH_API_ORIGIN and write conformance-report.json.
set -eu

origin="${ZARISH_API_ORIGIN:-http://localhost:8080}"
output="${1:-conformance-report.json}"

echo "checking $origin"
status=0
cargo run --quiet --locked -p zarish-conformance -- \
  --base-url "$origin" --format json --output "$output" || status=$?
cargo run --quiet --locked -p zarish-conformance -- \
  --base-url "$origin" --format text || true
exit "$status"
