//! End-to-end scenarios across ZarishHealth components.
//!
//! A scenario is a function that drives a server through HTTP and returns findings, the same type
//! the conformance checks use. Scenarios use synthetic fixtures only (`fixtures/`), never real
//! data. They need a running server; without `ZARISH_API_ORIGIN` the live test suite skips.

pub mod harness;
pub mod scenarios;

pub use harness::Context;
pub use scenarios::{Scenario, all};
