//! Identifier rules: UUIDv7 resource IDs (RFC 9562) and no personal data in URIs.

use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

#[allow(clippy::expect_used)] // the patterns below are constants that are tested
fn cached(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("constant regular expression"))
}

fn uuid_v7() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    cached(
        &R,
        r"^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$",
    )
}

fn uuid_any() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    cached(&R, r"(?i)[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
}

fn email() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    cached(&R, r"[A-Za-z0-9._%+-]+(@|%40)[A-Za-z0-9.-]+\.[A-Za-z]{2,}")
}

fn digits() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    cached(&R, r"[0-9]{8,}")
}

fn phone() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    cached(&R, r"(\+|%2[Bb])[0-9]{6,}")
}

fn iso_date() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    cached(&R, r"(19|20)[0-9]{2}-[0-9]{2}-[0-9]{2}")
}

/// RFC 9562 UUID version 7, lower-case, hyphenated.
pub fn is_uuid_v7(value: &str) -> bool {
    uuid_v7().is_match(value)
}

const PERSONAL_QUERY_KEYS: [&str; 10] = [
    "dob",
    "birthdate",
    "birth_date",
    "phone",
    "email",
    "nid",
    "national_id",
    "passport",
    "given_name",
    "family_name",
];

/// Describe personal data found in a URI path or query, or `None`.
///
/// Heuristics only: long digit runs (national IDs, phone numbers, ProGress IDs), e-mail addresses,
/// `+` phone numbers, ISO dates in the path, and query keys such as `dob` or `phone`.
/// UUIDs are removed first so identifiers are not mistaken for numbers.
pub fn personal_data_in_uri(uri: &str) -> Option<String> {
    let (path, query) = match uri.split_once('?') {
        Some((p, q)) => (p, q),
        None => (uri, ""),
    };
    let path = path.split('#').next().unwrap_or(path);
    let stripped = uuid_any().replace_all(path, "");
    if email().is_match(&stripped) {
        return Some("e-mail address in path".to_string());
    }
    if phone().is_match(&stripped) {
        return Some("phone number in path".to_string());
    }
    if digits().is_match(&stripped) {
        return Some("long digit sequence in path (national ID, phone or card number?)".to_string());
    }
    if iso_date().is_match(&stripped) {
        return Some("date in path (date of birth?)".to_string());
    }
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = key.to_ascii_lowercase();
        if PERSONAL_QUERY_KEYS.contains(&key.as_str()) {
            return Some(format!("query parameter `{key}` carries personal data"));
        }
        if email().is_match(value) || phone().is_match(value) || digits().is_match(&uuid_any().replace_all(value, "")) {
            return Some(format!("value of `{key}` looks like personal data"));
        }
    }
    None
}

/// JSON pointers of resource `id` values that are not UUIDv7.
///
/// A resource is an object with a `resourceType` member, or an element of an `items` array.
pub fn non_uuid_v7_ids(body: &Value) -> Vec<String> {
    let mut bad = Vec::new();
    walk(body, "", false, &mut bad);
    bad
}

fn walk(value: &Value, pointer: &str, is_item: bool, bad: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if (is_item || map.contains_key("resourceType"))
                && let Some(Value::String(id)) = map.get("id")
                && !is_uuid_v7(id)
            {
                bad.push(format!("{pointer}/id = {id}"));
            }
            for (k, v) in map {
                let child = format!("{pointer}/{k}");
                walk(v, &child, false, bad);
            }
        }
        Value::Array(items) => {
            let in_items = pointer.ends_with("/items");
            for (i, v) in items.iter().enumerate() {
                walk(v, &format!("{pointer}/{i}"), in_items, bad);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn uuid_v7_detection() {
        assert!(is_uuid_v7("0192f4a8-7b3c-7d1e-9a2b-3c4d5e6f7a8b"));
        assert!(!is_uuid_v7("0192f4a8-7b3c-4d1e-9a2b-3c4d5e6f7a8b")); // v4
        assert!(!is_uuid_v7("0192F4A8-7B3C-7D1E-9A2B-3C4D5E6F7A8B")); // upper case
        assert!(!is_uuid_v7("0192f4a8-7b3c-7d1e-1a2b-3c4d5e6f7a8b")); // bad variant
        assert!(!is_uuid_v7("123"));
    }

    #[test]
    fn clean_uris_pass() {
        for u in [
            "/api/v1/sites/0192f4a8-7b3c-7d1e-9a2b-3c4d5e6f7a8b",
            "/fhir/Patient/0192f4a8-7b3c-7d1e-9a2b-3c4d5e6f7a8b",
            "/api/v1/sites?page_size=50&updated_since=2026-10-14T00:00:00Z",
            "/fhir/Observation?patient=0192f4a8-7b3c-7d1e-9a2b-3c4d5e6f7a8b&_count=20",
            "/api/v1/sites/site-bd-coxs-bazar-01",
        ] {
            assert_eq!(personal_data_in_uri(u), None, "{u}");
        }
    }

    #[test]
    fn personal_data_is_found() {
        for u in [
            "/api/v1/patients/BD19900101010112345",
            "/api/v1/patients/01712345678",
            "/api/v1/patients/%2B8801712345678",
            "/api/v1/patients/a.b@example.test",
            "/api/v1/patients/1990-01-01",
            "/fhir/Patient?birthdate=1990-01-01",
            "/fhir/Patient?phone=017",
            "/api/v1/search?q=a.b@example.test",
            "/api/v1/search?q=19900101010112345",
        ] {
            assert!(personal_data_in_uri(u).is_some(), "{u}");
        }
    }

    #[test]
    fn ids_are_checked_on_resources_and_items() {
        let body = json!({
            "items": [
                { "id": "0192f4a8-7b3c-7d1e-9a2b-3c4d5e6f7a8b" },
                { "id": "123" }
            ],
            "other": { "id": "not-checked" },
            "entry": [{ "resource": { "resourceType": "Patient", "id": "abc" } }]
        });
        let bad = non_uuid_v7_ids(&body);
        assert_eq!(bad.len(), 2, "{bad:?}");
        assert!(bad.iter().any(|b| b.starts_with("/items/1/id")));
        assert!(bad.iter().any(|b| b.contains("/entry/0/resource/id")));
    }
}
