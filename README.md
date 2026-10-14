# builder

Build, conformance and release-evidence workspace of the ZarishHealth organization.

`builder` does not ship product code. It checks that the other repositories obey
the organization's naming and standards rules, runs cross-repository end-to-end
tests against synthetic data, and keeps the evidence (checksums, SBOMs,
provenance, test reports) for each release.

| Item | Value |
| --- | --- |
| Repository | `https://github.com/zarishhealth/builder` |
| Pages URL | none (not published) |
| Raw file URL pattern | `https://raw.githubusercontent.com/zarishhealth/builder/main/<path>` |
| Language | Rust (2024 edition, toolchain pinned in `rust-toolchain.toml`) |
| Licence | Apache-2.0 (code), CC-BY-4.0 (docs); see `LICENSES/` and `REUSE.toml` |
| Data | synthetic only; never PHI, never secrets |
| Governing document | `BLUEPRINT.md` v2.0.0, section 6 |

---

## 1. Responsibilities

1. **Naming lint**: enforce BLUEPRINT section 4 (repos, branches, directories,
   files, URL segments, Rust, packages) on every repository.
2. **Conformance**: check that a running `zarish-server` serves the documents
   and headers the standards require (well-known, OpenAPI, FHIR, MCP, problem
   details).
3. **End-to-end tests**: drive `core`, `api`, `fhir`, `mcp` and `app` together
   (sync, conflict queue, auth) against synthetic fixtures.
4. **Release evidence**: collect and verify checksums, SBOMs, signatures and
   build provenance for every tagged release.
5. **Architecture views**: system-level diagrams as code. Decisions (ADRs) live
   in the `docs` repository, not here.

Not here: product code (`core`, `app`, `mcp`), contracts (`api`), the
Implementation Guide (`fhir`), clinical content (`content`), deployment
(`deploy`).

---

## 2. Skeleton

```text
builder/
├── .github/
│   ├── workflows/
│   │   ├── ci.yml                         ← fmt, clippy, test, deny
│   │   ├── naming-lint.yml                ← runs zarish-naming-lint on all org repos
│   │   ├── conformance.yml                ← boots server from compose/, runs conformance
│   │   ├── e2e.yml                        ← end-to-end suites
│   │   ├── release-evidence.yml           ← triggered by a release in any repo
│   │   └── security.yml                   ← cargo-audit, secret scan, dependency review
│   ├── ISSUE_TEMPLATE/config.yml          ← inherits org templates
│   └── PULL_REQUEST_TEMPLATE.md
├── crates/
│   ├── zarish-naming-lint/                ← [bin+lib] implements BLUEPRINT section 4
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   │   ├── main.rs
│   │   │   ├── config.rs
│   │   │   ├── rules/
│   │   │   │   ├── mod.rs
│   │   │   │   ├── repository.rs          ← 4.1
│   │   │   │   ├── branch_and_tag.rs      ← 4.2
│   │   │   │   ├── directory.rs           ← 4.3
│   │   │   │   ├── file.rs                ← 4.4
│   │   │   │   ├── url_segment.rs         ← 4.5
│   │   │   │   └── rust_package.rs        ← 4.6
│   │   │   └── report.rs                  ← text, JSON, SARIF
│   │   └── tests/
│   ├── zarish-conformance/                ← [lib] protocol and standards checks
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── well_known/
│   │   │   │   ├── mod.rs
│   │   │   │   ├── security_txt.rs        ← RFC 9116
│   │   │   │   ├── api_catalog.rs         ← RFC 9727
│   │   │   │   ├── oauth_server_metadata.rs   ← RFC 8414
│   │   │   │   ├── oauth_protected_resource.rs ← RFC 9728
│   │   │   │   ├── smart_configuration.rs ← SMART App Launch
│   │   │   │   └── mcp_discovery.rs
│   │   │   ├── problem_details.rs         ← RFC 9457
│   │   │   ├── openapi.rs                 ← spec matches live routes
│   │   │   ├── fhir_capability.rs         ← /fhir/metadata
│   │   │   ├── mcp_protocol.rs            ← 2026-07-28 stateless rules
│   │   │   ├── headers.rs                 ← Deprecation, Sunset, Link, caching
│   │   │   └── identifiers.rs             ← UUIDv7, no PHI in URIs
│   │   └── tests/
│   └── zarish-e2e/                        ← [test crate] cross-repository scenarios
│       ├── Cargo.toml
│       ├── src/
│       │   ├── lib.rs
│       │   ├── harness.rs                 ← starts compose stack, test clients
│       │   └── scenarios/
│       │       ├── mod.rs
│       │       ├── patient_registration.rs
│       │       ├── lan_sync.rs
│       │       ├── conflict_review_queue.rs
│       │       ├── offline_reconnect.rs
│       │       ├── auth_token_lifecycle.rs
│       │       └── mcp_read_only_access.rs
│       └── tests/
├── fixtures/                              ← SYNTHETIC DATA ONLY
│   ├── fhir/
│   │   └── patients/                      ← generated, clearly fake
│   ├── forms/
│   ├── sync/
│   └── README.md
├── compose/
│   ├── compose.yaml                       ← server + SQLite volume + optional PostgreSQL
│   ├── compose.postgres.yaml
│   └── env.example                        ← placeholders only
├── architecture/
│   ├── context.md                         ← system context
│   ├── containers.md                      ← containers and trust boundaries
│   ├── sync-flow.md
│   ├── auth-flow.md
│   └── diagrams/
│       ├── context.mmd                    ← Mermaid sources
│       ├── containers.mmd
│       ├── sync-flow.mmd
│       └── auth-flow.mmd
├── releases/                              ← one directory per release, immutable once merged
│   ├── README.md
│   ├── template/
│   │   ├── evidence.md
│   │   ├── SHA256SUMS
│   │   ├── sbom.cdx.json
│   │   ├── provenance.intoto.jsonl
│   │   └── test-report.md
│   └── v1-4-0/                            ← tag v1.4.0, dots become hyphens
│       └── (same files as template/)
├── policies/
│   ├── naming.toml                        ← machine-readable copy of section 4 rules
│   ├── allowed-exceptions.toml            ← section 4.9, complete list
│   └── repositories.toml                  ← which repos the linter checks
├── scripts/
│   ├── bootstrap.sh
│   ├── collect-evidence.sh
│   ├── verify-evidence.sh
│   └── run-conformance.sh
├── docs/
│   ├── running-locally.md
│   ├── adding-a-rule.md
│   ├── adding-a-scenario.md
│   └── release-evidence.md
├── LICENSES/
│   ├── Apache-2.0.txt
│   └── CC-BY-4.0.txt
├── .gitignore
├── .editorconfig
├── Cargo.toml                             ← [workspace]
├── Cargo.lock
├── rust-toolchain.toml
├── rustfmt.toml
├── clippy.toml
├── deny.toml                              ← licences, advisories, bans
├── REUSE.toml
├── AGENTS.md
├── CHANGELOG.md
├── CODEOWNERS
├── CONTRIBUTING.md                        ← inherits from .github; repo specifics only
├── LICENSE
├── README.md
└── SECURITY.md                            ← inherits from .github
```

---

## 3. What each top-level path is for

| Path | Purpose | Notes |
| --- | --- | --- |
| `crates/zarish-naming-lint` | CLI that fails CI when a repository breaks the naming rules | Reads `policies/`. Exit code 0 pass, 1 violations, 2 tool error |
| `crates/zarish-conformance` | Library of checks against a running server | Used by `conformance.yml` and by `zarish-e2e` |
| `crates/zarish-e2e` | Multi-component scenarios | Only synthetic fixtures; slow suites are tagged and run nightly |
| `fixtures/` | Synthetic patients, forms, sync logs | Must carry a "synthetic" marker in every file; CI scans for real-looking identifiers |
| `compose/` | Local and CI stack | `env.example` holds placeholders; real values come from CI secrets |
| `architecture/` | System views as text and Mermaid | Decisions go to `docs/architecture/adr/` |
| `releases/` | Evidence per tagged release | Append-only; a correction is a new file, never an edit |
| `policies/` | Rules as data | The linter and humans read the same files |
| `scripts/` | Thin wrappers around the crates | `kebab-case.sh`, POSIX shell, `shellcheck` clean |
| `docs/` | How to run and extend this repo | User handbook stays in the `docs` repository |

---

## 4. Naming used inside this repository

All of BLUEPRINT section 4 applies. Specifics:

| Item | Rule | Example |
| --- | --- | --- |
| Crates | `zarish-<domain>[-<role>]`, no `-rust` | `zarish-naming-lint` |
| Rust files | `snake_case.rs` | `security_txt.rs` |
| Everything else | lowercase kebab-case | `release-evidence.yml` |
| Release directories | tag with dots turned into hyphens | `v1-4-0` |
| Evidence files | fixed names, so URLs stay stable | `SHA256SUMS`, `sbom.cdx.json` |
| Scenario modules | one behaviour per file, named for the behaviour | `conflict_review_queue.rs` |
| Policy keys | `snake_case` (YAML/TOML config rule) | `allowed_exceptions` |

Release evidence file names are fixed and have no version numbers inside them,
because the directory already carries the version.

---

## 5. Evidence per release

Each `releases/vX-Y-Z/` directory contains:

| File | Content |
| --- | --- |
| `evidence.md` | Component, tag, commit, build date (RFC 3339 UTC), who approved |
| `SHA256SUMS` | Checksums of all release assets |
| `sbom.cdx.json` | CycloneDX SBOM |
| `provenance.intoto.jsonl` | Build provenance attestation |
| `test-report.md` | Summary of conformance, naming-lint and end-to-end runs |

`scripts/verify-evidence.sh <release>` re-checks hashes and attestation before a
release is announced.

---

## 6. Getting started

```sh
git clone https://github.com/zarishhealth/builder.git
cd builder
./scripts/bootstrap.sh              # checks toolchain from rust-toolchain.toml

cargo run -p zarish-naming-lint -- --config policies/naming.toml --repo ../core
./scripts/run-conformance.sh        # boots compose stack, runs conformance checks
cargo test -p zarish-e2e            # end-to-end scenarios
```

Environment values come from `compose/env.example`. Copy it to an untracked
file and never commit the copy.

---

## 7. Continuous integration

| Workflow | Trigger | Result |
| --- | --- | --- |
| `ci.yml` | pull request, push to `main` | fmt, clippy, unit tests, `cargo deny` |
| `naming-lint.yml` | pull request, nightly, `workflow_dispatch` | Lints every repo in `policies/repositories.toml` |
| `conformance.yml` | pull request, nightly | Boots the stack, runs `zarish-conformance` |
| `e2e.yml` | nightly, `workflow_dispatch` | Runs `zarish-e2e` |
| `release-evidence.yml` | release published in an org repo | Writes `releases/<tag>/` via pull request |
| `security.yml` | pull request, weekly | `cargo audit`, secret scan, dependency review |

Third-party Actions are pinned to full commit SHAs. Workflows use the reusable
files from `zarishhealth/.github` where one exists.

---

## 8. Contributing

- Branches: `feat/<issue>-<slug>`, `fix/…`, `docs/…`, `chore/…`.
- Commits: Conventional Commits, for example `feat(naming-lint): reject uppercase directories`.
- A new rule needs a failing fixture, a passing fixture and a line in `policies/`.
- A new scenario needs synthetic fixtures and must not need network access.
- Report vulnerabilities through the organization's `SECURITY.md`, not issues.

## 9. Status

Skeleton only. Build order: `zarish-naming-lint` first (it protects every other
repository), then `zarish-conformance`, then `zarish-e2e`, then release
evidence automation.

---

**Made with ❤️ for the Global Health Community**

*zarishhealth — Digital Public Infrastructure for Healthcare*

---
