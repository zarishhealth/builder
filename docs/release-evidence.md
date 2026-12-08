# Release evidence

Evidence is created after another organization repository publishes a release.

1. The releasing repository sends `repository_dispatch` of type `release-published` to `builder` with
   `{"repository": "core", "tag": "v1.4.0"}`, or a maintainer runs the `release-evidence` workflow
   by hand.
2. `scripts/collect-evidence.sh <repository> <tag>` downloads the release assets, writes `SHA256SUMS`,
   copies the CycloneDX SBOM and the provenance attestation when the release has them, and lists
   anything missing in `evidence.md`.
3. `scripts/verify-evidence.sh releases/<directory>` checks the required files and checksum-line shape,
   and rejects incomplete `pending` approval or test-result placeholders.
4. The workflow opens a pull request. A person from the `release` team fills in "Approved by" and the
   test report, then merges.

The directory name comes from `scripts/evidence-dir-name.sh`. Merged directories are never edited.

Not done yet: cryptographic verification of the attestation. `verify-evidence.sh` checks only that the
files exist and are well formed.
