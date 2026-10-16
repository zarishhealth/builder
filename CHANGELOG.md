# Changelog

All notable changes are recorded here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning: [SemVer 2.0.0](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `zarish-naming-lint`: checks repositories against BLUEPRINT.md section 4 (repositories, branches
  and tags, directories, files, URL segments, Rust packages); text, JSON and SARIF reports.
- `zarish-conformance`: checks a running server (`security.txt`, API catalog, OAuth metadata, SMART
  configuration, MCP server card and protocol, FHIR CapabilityStatement, problem details, headers,
  identifiers, OpenAPI).
- `zarish-e2e`: scenarios for registration, sync, reconnect, conflict review, authentication and MCP.
- Workflows, scripts, compose stack, architecture views and release-evidence template.
