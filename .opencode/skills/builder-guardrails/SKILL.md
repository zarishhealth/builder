# Builder guardrails

Project rules for every agent working in `zarishhealth/builder`.
Source of truth for behavior: `AGENTS.md`. Naming truth: `BLUEPRINT.md`
section 4 (local copy) — upstream truth lives in the `docs` repository.

## Must

- Check-only repo: never add product code. Change order: blueprint, then
  `policies/`, then code, in one change.
- Build: `cargo test --workspace` (toolchain pinned in `rust-toolchain.toml`).
  Pre-PR: `cargo fmt --all --check`, strict clippy
  (`cargo clippy --workspace --all-targets -- -D warnings`), no `unwrap` or
  `expect` outside tests.
- Synthetic fixtures only: `synthetic-*` names, `synthetic` marker, no real
  names/phones/IDs/coordinates/secrets. Run `scripts/check-fixtures.sh`.
- Names: lowercase kebab-case files/dirs, Rust `snake_case.rs`, crates
  `zarish-<domain>`. OpenCode project lives in `opencode.jsonc` plus
  `.opencode/agents/`, `.opencode/commands/`, `.opencode/skills/`
  (`.opencode` is a tool-mandated exception, see
  `policies/allowed-exceptions.toml`).
- No hard-coded hostname: use `ZARISH_API_ORIGIN`.
- `releases/` is append-only. Never edit a merged evidence directory.

## Must not

- `git push`, `gh run`, `gh release`, or any workflow dispatch without an
  explicit user request (local-only mode).
- Commit `conformance-report.json`, `.env`, or `target/`.
- Reuse or renumber rule IDs (`docs/adding-a-rule.md`) or finding IDs
  (`docs/adding-a-scenario.md`).
