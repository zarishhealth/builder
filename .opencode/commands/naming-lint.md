---
description: Lint naming rules against BLUEPRINT section 4
agent: build
---

Run the naming lint and summarize violations by rule:

!`cargo run --locked -p zarish-naming-lint -- check --repo . --config policies/naming.toml --git-refs`

Target $ARGUMENTS when given (e.g. a checkouts/<repo> path).
