---
description: Format, clippy, test, and fixture check
agent: build
---

Run the pre-PR gate in order and report each step PASS/FAIL:

!`cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked && ./scripts/check-fixtures.sh`

Focus $ARGUMENTS if given.
