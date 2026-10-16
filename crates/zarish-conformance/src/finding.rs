//! Check results and the report that collects them.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Warn,
    Fail,
    Skip,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Warn => "warn",
            Status::Fail => "FAIL",
            Status::Skip => "skip",
        }
    }
}

/// One result: a stable id, a status and a human-readable detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub id: String,
    pub status: Status,
    pub detail: String,
}

impl Finding {
    pub fn new(id: &str, status: Status, detail: impl Into<String>) -> Self {
        Self {
            id: id.to_string(),
            status,
            detail: detail.into(),
        }
    }
    pub fn pass(id: &str, detail: impl Into<String>) -> Self {
        Self::new(id, Status::Pass, detail)
    }
    pub fn warn(id: &str, detail: impl Into<String>) -> Self {
        Self::new(id, Status::Warn, detail)
    }
    pub fn fail(id: &str, detail: impl Into<String>) -> Self {
        Self::new(id, Status::Fail, detail)
    }
    pub fn skip(id: &str, detail: impl Into<String>) -> Self {
        Self::new(id, Status::Skip, detail)
    }
}

/// Turn a list of problems into findings: one pass if empty, otherwise one failure per problem.
pub fn from_problems(id: &str, ok_detail: &str, problems: Vec<String>) -> Vec<Finding> {
    if problems.is_empty() {
        vec![Finding::pass(id, ok_detail)]
    } else {
        problems.into_iter().map(|p| Finding::fail(id, p)).collect()
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ConformanceReport {
    pub base_url: String,
    pub findings: Vec<Finding>,
}

impl ConformanceReport {
    pub fn count(&self, status: Status) -> usize {
        self.findings.iter().filter(|f| f.status == status).count()
    }

    pub fn failed(&self) -> bool {
        self.count(Status::Fail) > 0
    }

    pub fn to_text(&self) -> String {
        let mut out = format!("zarish-conformance: {}\n", self.base_url);
        for f in &self.findings {
            out.push_str(&format!("  {:<5} {:<28} {}\n", f.status.label(), f.id, f.detail));
        }
        out.push_str(&format!(
            "Result: {} pass, {} warn, {} fail, {} skip\n",
            self.count(Status::Pass),
            self.count(Status::Warn),
            self.count(Status::Fail),
            self.count(Status::Skip)
        ));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problems_become_findings() {
        assert_eq!(from_problems("X", "ok", vec![])[0].status, Status::Pass);
        let f = from_problems("X", "ok", vec!["a".into(), "b".into()]);
        assert_eq!(f.len(), 2);
        assert!(f.iter().all(|f| f.status == Status::Fail));
    }

    #[test]
    fn report_counts() {
        let r = ConformanceReport {
            base_url: "http://x".into(),
            findings: vec![
                Finding::pass("A", "x"),
                Finding::warn("B", "y"),
                Finding::fail("C", "z"),
            ],
        };
        assert!(r.failed());
        assert!(r.to_text().contains("1 pass, 1 warn, 1 fail, 0 skip"));
    }
}
