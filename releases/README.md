# releases

Evidence for each tagged release of an organization repository. Append-only: once merged, a
directory is never edited. A correction is a new file in the same directory added by a new pull
request, with the reason in `evidence.md`.

Directory name: `<repository>-<tag>` in lowercase kebab-case, dots become hyphens, a leading dot of the
repository name is dropped. `core` + `v1.4.0` gives `core-v1-4-0`; `.github` + `v1.0.0` gives
`github-v1-0-0`. `scripts/evidence-dir-name.sh` prints it.

Files in each directory:

| File | Content |
| --- | --- |
| `evidence.md` | Component, tag, commit, dates (RFC 3339 UTC), who approved, missing evidence |
| `SHA256SUMS` | Checksums of the release assets |
| `sbom.cdx.json` | CycloneDX SBOM |
| `provenance.intoto.jsonl` | Build provenance attestation |
| `test-report.md` | Naming-lint, conformance and end-to-end results for the commit |

`template/` shows the shape. Create real directories with `scripts/collect-evidence.sh`.
Check one with `scripts/verify-evidence.sh releases/<directory>`.
