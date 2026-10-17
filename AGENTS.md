# AGENTS.md — builder

No product code here. This repo lints, tests, and evidences the other ZarishHealth repos via three crates: `crates/zarish-naming-lint` (bin+lib), `crates/zarish-conformance` (lib vs live server), `crates/zarish-e2e` (scenarios).

## Verify (exact, in this order)

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
./scripts/check-fixtures.sh
shellcheck scripts/*.sh   # CI runs this; scripts are POSIX sh, kebab-case names
cargo deny check           # licences/advisories/bans per deny.toml
```

- Toolchain is pinned in `rust-toolchain.toml` (1.99.1); `rustup` installs it on first use. MSRV 1.99.
- Focused: `cargo test -p zarish-e2e`, `cargo run -p zarish-naming-lint -- check --repo .`.
- No `unwrap`/`expect` outside tests (`clippy.toml` allows them in tests only; CI denies warnings).

## Rule-change order (one PR)

The blueprint (§4, lives in the `docs` repo, not here) first, then `policies/naming.toml` (+ `allowed-exceptions.toml` only for §4.9 items), then `crates/zarish-naming-lint`. Rule IDs (`report.rs` `RULES`) and `E2E-` finding IDs are stable — never reuse or renumber. Docs: `docs/adding-a-rule.md`, `docs/adding-a-scenario.md`.

## Gotchas agents hit

- Hostnames: never hard-code. Use `ZARISH_API_ORIGIN` (defaults to `http://localhost:8080` in `scripts/run-conformance.sh`). Live e2e tests skip without it; scripted `MockHttp` tests still run. Scenarios use only `fixtures/` and no network beyond the origin; missing creds → `skip` finding, never failure.
- Fixtures are synthetic-only: filename must be `synthetic-*.json`, every file must contain `"synthetic"`, and no `+<8 digits>`, 10+ digit runs, or emails (`scripts/check-fixtures.sh`). Never add real names/phones/IDs/coordinates/secrets.
- `releases/` is append-only: never edit a merged directory; corrections are new files via a new PR. Directory name is `<repo>-<tag>` with dots→hyphens and leading dot dropped (e.g. `core-v1-4-0`) — use `scripts/evidence-dir-name.sh <repo> <tag>`, not the old `vX-Y-Z/` sketch in `README.md`.
- Naming enforced here, not just documented: crates `zarish-<domain>` (no `-rust`/`-rs`), Rust files `snake_case.rs`, everything else lowercase kebab-case. Config keys: JSON `camelCase`, YAML/TOML `snake_case`.
- `naming-lint` exit codes: 0 pass, 1 violations, 2 tool error. `conformance` `--mcp-card-path` 404 reports `skip` (card location unsettled).
- `cargo deny` treats version-less path deps as wildcards (`bans wildcards = deny`): every entry in `[workspace.dependencies]` needs `version`, even `{ path = ... }` ones.
- No `serde_yaml_ng` (pulls unmaintained `unsafe-libyaml`, RUSTSEC-2024-0449, denied by `cargo deny`): parse YAML via `serde-saphyr`.
- Env files: copy `compose/env.example` to untracked `.env.local`, never commit the copy; `.env*` is unreadable to agents per `opencode.jsonc`. `git push`, `gh run/release`, and `releases/v*/**` edits require asking.
