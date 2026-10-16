//! The scenario catalogue. One behaviour per module.

pub mod auth_token_lifecycle;
pub mod conflict_review_queue;
pub mod lan_sync;
pub mod mcp_read_only_access;
pub mod offline_reconnect;
pub mod patient_registration;

use zarish_conformance::Finding;

use crate::harness::Context;

/// A named scenario.
pub struct Scenario {
    pub name: &'static str,
    pub run: fn(&Context) -> Vec<Finding>,
}

impl std::fmt::Debug for Scenario {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scenario").field("name", &self.name).finish()
    }
}

/// Every scenario, in run order.
pub fn all() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "auth-token-lifecycle",
            run: auth_token_lifecycle::run,
        },
        Scenario {
            name: "patient-registration",
            run: patient_registration::run,
        },
        Scenario {
            name: "lan-sync",
            run: lan_sync::run,
        },
        Scenario {
            name: "offline-reconnect",
            run: offline_reconnect::run,
        },
        Scenario {
            name: "conflict-review-queue",
            run: conflict_review_queue::run,
        },
        Scenario {
            name: "mcp-read-only-access",
            run: mcp_read_only_access::run,
        },
    ]
}

/// The last path segment of a `Location` header, when it is a UUIDv7.
pub(crate) fn location_id(location: &str) -> Option<&str> {
    let id = location.trim_end_matches('/').rsplit('/').next()?;
    zarish_conformance::identifiers::is_uuid_v7(id).then_some(id)
}
