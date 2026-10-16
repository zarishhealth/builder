//! RFC 9116: `/.well-known/security.txt`.

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::finding::{Finding, from_problems};
use crate::http::Http;

const ID: &str = "WK-SECURITY-TXT";
const PATH: &str = "/.well-known/security.txt";

/// Validate the text of a security.txt file against RFC 9116.
pub fn validate(body: &str, now: OffsetDateTime) -> Vec<Finding> {
    let mut contacts: Vec<String> = Vec::new();
    let mut expires: Vec<String> = Vec::new();
    let mut languages = 0usize;
    let mut problems: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut canonical: Vec<String> = Vec::new();

    for line in body.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') || line.starts_with("-----") || line.starts_with("Hash:") {
            continue;
        }
        let Some((field, value)) = line.split_once(':') else {
            continue; // PGP armour body or free text
        };
        let value = value.trim().to_string();
        match field.trim().to_ascii_lowercase().as_str() {
            "contact" => contacts.push(value),
            "expires" => expires.push(value),
            "preferred-languages" => languages += 1,
            "canonical" => canonical.push(value),
            _ => {}
        }
    }

    if contacts.is_empty() {
        problems.push("`Contact` is required".to_string());
    }
    for c in &contacts {
        let ok = c.starts_with("mailto:") || c.starts_with("tel:") || c.starts_with("https://");
        if !ok {
            problems.push(format!("`Contact: {c}` must be a mailto:, tel: or https: URI"));
        }
    }
    match expires.as_slice() {
        [] => problems.push("`Expires` is required".to_string()),
        [one] => match OffsetDateTime::parse(one, &Rfc3339) {
            Err(_) => problems.push(format!("`Expires: {one}` is not an RFC 3339 date-time")),
            Ok(when) => {
                if when <= now {
                    problems.push(format!("`Expires: {one}` is in the past"));
                } else if (when - now).whole_days() > 366 {
                    warnings.push(format!(
                        "`Expires: {one}` is more than a year away; RFC 9116 recommends less"
                    ));
                }
            }
        },
        _ => problems.push("`Expires` must appear exactly once".to_string()),
    }
    if languages > 1 {
        problems.push("`Preferred-Languages` must appear at most once".to_string());
    }
    for c in &canonical {
        if !c.starts_with("https://") {
            problems.push(format!("`Canonical: {c}` must be an https URL"));
        }
    }

    let mut out = from_problems(ID, "security.txt is valid", problems);
    out.extend(warnings.into_iter().map(|w| Finding::warn(ID, w)));
    out
}

/// Fetch and validate `/.well-known/security.txt`.
pub fn check(http: &dyn Http, now: OffsetDateTime) -> Vec<Finding> {
    let resp = match http.get(PATH) {
        Ok(r) => r,
        Err(e) => return vec![Finding::fail(ID, format!("GET {PATH}: {e}"))],
    };
    if resp.status != 200 {
        return vec![Finding::fail(
            ID,
            format!("GET {PATH}: expected 200, got {}", resp.status),
        )];
    }
    let mut out = Vec::new();
    if resp.media_type().as_deref() != Some("text/plain") {
        out.push(Finding::fail(
            ID,
            format!("Content-Type must be text/plain, got {:?}", resp.header("content-type")),
        ));
    }
    match resp.content_type_param("charset") {
        Some(c) if c.eq_ignore_ascii_case("utf-8") => {}
        other => out.push(Finding::fail(
            ID,
            format!("Content-Type must carry charset=utf-8, got {other:?}"),
        )),
    }
    out.extend(validate(&resp.text(), now));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Status;
    use crate::http::Response;
    use crate::testing::MockHttp;
    use time::macros::datetime;

    const NOW: OffsetDateTime = datetime!(2026-10-14 00:00 UTC);

    const BLUEPRINT_TEMPLATE: &str = "Contact: https://github.com/zarishhealth/.github/security/advisories/new\nExpires: 2027-10-14T00:00:00.000Z\nPreferred-Languages: en, bn\nCanonical: https://zarishhealth.github.io/.well-known/security.txt\nPolicy: https://github.com/zarishhealth/.github/blob/main/SECURITY.md\n";

    #[test]
    fn the_blueprint_template_is_valid() {
        let f = validate(BLUEPRINT_TEMPLATE, NOW);
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!(f[0].status, Status::Pass);
    }

    #[test]
    fn missing_and_bad_fields() {
        let f = validate("Policy: https://x.test\n", NOW);
        assert_eq!(f.len(), 2); // Contact and Expires
        let f = validate("Contact: http://insecure.test\nExpires: 2027-01-01T00:00:00Z\n", NOW);
        assert!(f.iter().any(|f| f.detail.contains("mailto:")));
        let f = validate("Contact: mailto:a@b.test\nExpires: yesterday\n", NOW);
        assert!(f.iter().any(|f| f.detail.contains("RFC 3339")));
        let f = validate("Contact: mailto:a@b.test\nExpires: 2026-01-01T00:00:00Z\n", NOW);
        assert!(f.iter().any(|f| f.detail.contains("past")));
        let f = validate(
            "Contact: mailto:a@b.test\nExpires: 2027-01-01T00:00:00Z\nExpires: 2027-02-01T00:00:00Z\n",
            NOW,
        );
        assert!(f.iter().any(|f| f.detail.contains("exactly once")));
        let f = validate(
            "Contact: mailto:a@b.test\nExpires: 2027-01-01T00:00:00Z\nPreferred-Languages: en\nPreferred-Languages: bn\n",
            NOW,
        );
        assert!(f.iter().any(|f| f.detail.contains("at most once")));
    }

    #[test]
    fn far_future_expiry_warns() {
        let f = validate("Contact: mailto:a@b.test\nExpires: 2030-01-01T00:00:00Z\n", NOW);
        assert!(f.iter().any(|f| f.status == Status::Warn));
    }

    #[test]
    fn pgp_clearsign_wrapper_is_tolerated() {
        let body = format!(
            "-----BEGIN PGP SIGNED MESSAGE-----\nHash: SHA512\n\n{BLUEPRINT_TEMPLATE}-----BEGIN PGP SIGNATURE-----\n\nabc\n-----END PGP SIGNATURE-----\n"
        );
        assert_eq!(validate(&body, NOW)[0].status, Status::Pass);
    }

    #[test]
    fn fetch_checks_media_type_and_charset() {
        let mut http = MockHttp::new();
        http.route(
            "GET",
            PATH,
            Response::new(200)
                .with_header("content-type", "text/plain; charset=utf-8")
                .with_body(BLUEPRINT_TEMPLATE),
        );
        assert!(check(&http, NOW).iter().all(|f| f.status == Status::Pass));

        let mut http = MockHttp::new();
        http.route(
            "GET",
            PATH,
            Response::new(200)
                .with_header("content-type", "text/html")
                .with_body(BLUEPRINT_TEMPLATE),
        );
        assert_eq!(check(&http, NOW).iter().filter(|f| f.status == Status::Fail).count(), 2);

        let http = MockHttp::new();
        assert_eq!(check(&http, NOW)[0].status, Status::Fail);
    }
}
