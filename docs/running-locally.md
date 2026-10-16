# Running locally

## Tools

Rust (installed through `rustup`; the pinned toolchain comes from `rust-toolchain.toml`), `git`, and
for the stack `docker` with the Compose plugin. Scripts also use `jq`; `gh` is needed only for release
evidence.

## Naming lint

```sh
cargo run -p zarish-naming-lint -- check --repo ../core --config policies/naming.toml --git-refs
cargo run -p zarish-naming-lint -- rules                # list the rules
cargo run -p zarish-naming-lint -- check --repo . --format sarif --output lint.sarif
```

Exit codes: `0` pass, `1` violations, `2` tool error. Add `--deny-warnings` to fail on warnings.

## Conformance

```sh
export ZARISH_API_ORIGIN=http://localhost:8080
cargo run -p zarish-conformance -- --base-url "$ZARISH_API_ORIGIN"
./scripts/run-conformance.sh              # also writes conformance-report.json
```

`--mcp-card-path` changes the MCP server-card path (not standardised yet; a 404 is reported as `skip`).

## End-to-end

```sh
export ZARISH_API_ORIGIN=http://localhost:8080
export ZARISH_E2E_TOKEN=<token with fhir, sync and mcp scopes>
cargo test -p zarish-e2e
```

Without `ZARISH_API_ORIGIN` the live test skips; the scripted tests still run.

## The stack

```sh
cp compose/env.example .env.local           # untracked; fill in values
export ZARISH_SERVER_IMAGE=ghcr.io/zarishhealth/zarish-server:<semver>
docker compose -f compose/compose.yaml up --wait
```

The server image does not exist until `core` publishes one.
