# Adding an end-to-end scenario

1. Create `crates/zarish-e2e/src/scenarios/<behaviour>.rs` (snake_case, one behaviour per file) with
   `pub fn run(ctx: &crate::Context) -> Vec<Finding>`.
2. Register it in `scenarios/mod.rs` (`pub mod` line and the `all()` list, kebab-case name).
3. Use only synthetic fixtures from `fixtures/`. A scenario that needs credentials it does not have
   returns a `skip` finding, never a failure.
4. Finding ids start with `E2E-` and are stable.
5. Add a scripted test to `crates/zarish-e2e/tests/scenarios.rs` against `MockHttp`, with a passing
   server and at least one failing case.
6. Scenarios must not need network access beyond `ZARISH_API_ORIGIN`.
