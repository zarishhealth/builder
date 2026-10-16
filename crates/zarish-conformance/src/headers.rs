//! Header rules: Deprecation (RFC 9745), Sunset (RFC 8594), security and CORS headers.

use time::OffsetDateTime;
use time::format_description::well_known::Rfc2822;

use crate::finding::Finding;
use crate::http::Response;

/// RFC 9745: `Deprecation: @<unix-seconds>` (an RFC 9651 Date).
pub fn parse_sf_date(value: &str) -> Option<i64> {
    value.trim().strip_prefix('@')?.parse().ok()
}

/// RFC 9110 HTTP-date (IMF-fixdate), e.g. `Sun, 06 Nov 1994 08:49:37 GMT`.
pub fn parse_http_date(value: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(value.trim(), &Rfc2822).ok()
}

/// Check `Deprecation`, `Sunset` and the deprecation `Link` on a response.
/// Returns nothing when the response is not deprecated.
pub fn check_deprecation(label: &str, resp: &Response) -> Vec<Finding> {
    let id = "HDR-DEPRECATION";
    let deprecation = resp.header("deprecation");
    let sunset = resp.header("sunset");
    if deprecation.is_none() && sunset.is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut deprecated_at = None;
    match deprecation {
        Some(v) => match parse_sf_date(v) {
            Some(ts) => deprecated_at = Some(ts),
            None => out.push(Finding::fail(
                id,
                format!("{label}: Deprecation must be an RFC 9651 date like `@1688169599`, got `{v}`"),
            )),
        },
        None => out.push(Finding::fail(
            id,
            format!("{label}: Sunset is present without Deprecation"),
        )),
    }
    if let Some(v) = sunset {
        match parse_http_date(v) {
            Some(date) => {
                if let Some(dep) = deprecated_at
                    && date.unix_timestamp() < dep
                {
                    out.push(Finding::fail(
                        id,
                        format!("{label}: Sunset ({v}) is earlier than the Deprecation date"),
                    ));
                }
            }
            None => out.push(Finding::fail(
                id,
                format!("{label}: Sunset must be an HTTP-date, got `{v}`"),
            )),
        }
    }
    let has_link = resp
        .header_all("link")
        .iter()
        .any(|l| l.contains("rel=\"deprecation\"") || l.contains("rel=deprecation"));
    if deprecation.is_some() && !has_link {
        out.push(Finding::warn(
            id,
            format!("{label}: Deprecation without a Link with rel=\"deprecation\""),
        ));
    }
    if out.is_empty() {
        out.push(Finding::pass(
            id,
            format!("{label}: deprecation headers are well formed"),
        ));
    }
    out
}

/// BLUEPRINT 8.1: `X-Content-Type-Options: nosniff` everywhere, `Cache-Control: no-store` on personal data.
pub fn check_security_headers(label: &str, resp: &Response, personal_data: bool) -> Vec<Finding> {
    let id = "HDR-SECURITY";
    let mut out = Vec::new();
    match resp.header("x-content-type-options") {
        Some(v) if v.trim().eq_ignore_ascii_case("nosniff") => {}
        Some(v) => out.push(Finding::fail(
            id,
            format!("{label}: X-Content-Type-Options must be `nosniff`, got `{v}`"),
        )),
        None => out.push(Finding::fail(
            id,
            format!("{label}: missing X-Content-Type-Options: nosniff"),
        )),
    }
    if personal_data {
        let no_store = resp
            .header("cache-control")
            .is_some_and(|v| v.to_ascii_lowercase().split(',').any(|d| d.trim() == "no-store"));
        if !no_store {
            out.push(Finding::fail(
                id,
                format!("{label}: responses with personal data need Cache-Control: no-store"),
            ));
        }
    }
    if out.is_empty() {
        out.push(Finding::pass(id, format!("{label}: security headers present")));
    }
    out
}

/// BLUEPRINT 8.1: never `Access-Control-Allow-Origin: *` on authenticated endpoints.
pub fn check_cors_not_wildcard(label: &str, resp: &Response) -> Finding {
    let id = "HDR-CORS";
    match resp.header("access-control-allow-origin") {
        Some("*") => Finding::fail(
            id,
            format!("{label}: Access-Control-Allow-Origin is `*` on an authenticated endpoint"),
        ),
        _ => Finding::pass(id, format!("{label}: no wildcard CORS")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Status;

    #[test]
    fn date_parsers() {
        assert_eq!(parse_sf_date("@1688169599"), Some(1_688_169_599));
        assert_eq!(parse_sf_date("true"), None);
        assert_eq!(parse_sf_date("1688169599"), None);
        let d = parse_http_date("Sun, 06 Nov 1994 08:49:37 GMT").expect("date");
        assert_eq!(d.unix_timestamp(), 784_111_777);
        assert!(parse_http_date("1994-11-06").is_none());
    }

    #[test]
    fn well_formed_deprecation_passes() {
        let r = Response::new(200)
            .with_header("Deprecation", "@1688169599")
            .with_header("Sunset", "Wed, 11 Nov 2026 23:59:59 GMT")
            .with_header("Link", "<https://zarishhealth.github.io/docs/>; rel=\"deprecation\"");
        let f = check_deprecation("GET /api/v1/x", &r);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].status, Status::Pass);
    }

    #[test]
    fn deprecation_problems() {
        assert!(check_deprecation("x", &Response::new(200)).is_empty());
        let bad_dep = Response::new(200).with_header("Deprecation", "true");
        assert!(
            check_deprecation("x", &bad_dep)
                .iter()
                .any(|f| f.status == Status::Fail)
        );
        let sunset_only = Response::new(200).with_header("Sunset", "Wed, 11 Nov 2026 23:59:59 GMT");
        assert!(
            check_deprecation("x", &sunset_only)
                .iter()
                .any(|f| f.status == Status::Fail)
        );
        let early = Response::new(200)
            .with_header("Deprecation", "@1893456000") // 2030
            .with_header("Sunset", "Wed, 11 Nov 2026 23:59:59 GMT");
        assert!(
            check_deprecation("x", &early)
                .iter()
                .any(|f| f.detail.contains("earlier"))
        );
        let no_link = Response::new(200).with_header("Deprecation", "@1688169599");
        assert!(
            check_deprecation("x", &no_link)
                .iter()
                .any(|f| f.status == Status::Warn)
        );
    }

    #[test]
    fn security_headers() {
        let ok = Response::new(200)
            .with_header("X-Content-Type-Options", "nosniff")
            .with_header("Cache-Control", "private, no-store");
        assert_eq!(check_security_headers("x", &ok, true)[0].status, Status::Pass);
        let missing = Response::new(200);
        assert_eq!(check_security_headers("x", &missing, true).len(), 2);
        assert_eq!(check_security_headers("x", &missing, false).len(), 1);
    }

    #[test]
    fn cors() {
        let star = Response::new(200).with_header("Access-Control-Allow-Origin", "*");
        assert_eq!(check_cors_not_wildcard("x", &star).status, Status::Fail);
        assert_eq!(check_cors_not_wildcard("x", &Response::new(200)).status, Status::Pass);
    }
}
