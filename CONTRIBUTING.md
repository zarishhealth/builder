# Contributing to builder

General rules (code of conduct, support, governance) come from the organization's `.github`
repository. This file lists what is specific to `builder`.

## Setup

```sh
git clone https://github.com/zarishhealth/builder.git
cd builder
./scripts/bootstrap.sh
```

## Before opening a pull request

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
./scripts/check-fixtures.sh
```

## Rules

- Branches: `<type>/<slug>` where `<type>` is `feat`, `fix`, `docs`, `chore`, `refactor` or `test`; a leading issue number is allowed (`feat/142-sync-conflict-queue`).
- Commits: Conventional Commits, for example `feat(naming-lint): reject uppercase directories`.
- New naming rule: add it to `policies/naming.toml`, add a failing and a passing test, and list it in
  `docs/adding-a-rule.md`'s table in the same change.
- New scenario: see `docs/adding-a-scenario.md`. It must use synthetic fixtures and no outside network.
- Report vulnerabilities as described in `SECURITY.md`, not in public issues.
