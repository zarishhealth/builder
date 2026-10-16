# Adding a naming rule

1. Change `BLUEPRINT.md` section 4 in the `docs` repository first.
2. Put the rule in data, `policies/naming.toml`. Exceptions go in `policies/allowed-exceptions.toml`
   and must also be in blueprint section 4.9.
3. Implement the check in `crates/zarish-naming-lint/src/rules/<topic>.rs` and register its rule id and
   description in `report.rs` (`RULES`).
4. Add a unit test with a passing and a failing input next to the code.
5. If the rule needs a whole repository to show up, add a case to
   `crates/zarish-naming-lint/tests/repository_checks.rs` that builds a temporary checkout.
6. Run `cargo run -p zarish-naming-lint -- check --repo .` on this repository; it must stay clean.

Rule ids are stable: never reuse or renumber one.
