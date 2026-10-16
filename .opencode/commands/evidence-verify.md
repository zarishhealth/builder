---
description: Verify release evidence directory shape
agent: build
---

Verify the evidence directory given in $ARGUMENTS:

!`./scripts/verify-evidence.sh $ARGUMENTS`

Report missing files, bad checksums, and the known trust gap (shape-only, no attestation crypto).
