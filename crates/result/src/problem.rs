use std::{collections::BTreeMap, fmt, sync::OnceLock};

use http::StatusCode;
use serde::{Serialize, Serializer};
use serde_json::Value;

const DEFAULT_DOMAIN: &str = "bitshift.systems";
static DOMAIN: OnceLock<&'static str> = OnceLock::new();

/// Sets the application-wide problem type domain before generating any types.
///
/// Repeat calls with the same domain are harmless. Changing the domain after
/// it has been configured or used would change the identity of problem types.
pub fn set_problem_domain(domain: &'static str) -> Result<(), ProblemDomainError> {
    if !valid_domain(domain) {
        return Err(ProblemDomainError::InvalidDomain);
    }

    if *DOMAIN.get_or_init(|| domain) == domain {
        Ok(())
    } else {
        Err(ProblemDomainError::AlreadyConfigured)
    }
}

/// The configured problem domain, defaulting to `bitshift.systems`.
pub fn problem_domain() -> &'static str {
    DOMAIN.get_or_init(|| DEFAULT_DOMAIN)
}

/// Configure the problem type domain once, during application startup.
///
/// ```rust
/// # #[cfg(feature = "http")]
/// # fn main() {
/// bitkit_result::domain!("api.example.com").unwrap();
/// # }
/// # #[cfg(not(feature = "http"))]
/// # fn main() {}
/// ```
#[macro_export]
macro_rules! domain {
    ($domain:expr $(,)?) => {
        $crate::set_problem_domain($domain)
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemDomainError {
    InvalidDomain,
    AlreadyConfigured,
}

impl fmt::Display for ProblemDomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidDomain => {
                "problem domain must be a DNS hostname without a scheme, port or path"
            }
            Self::AlreadyConfigured => "problem domain is already configured",
        })
    }
}

impl std::error::Error for ProblemDomainError {}

fn valid_domain(domain: &str) -> bool {
    domain.len() <= 253
        && domain.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label.as_bytes()[0].is_ascii_alphanumeric()
                && label.as_bytes()[label.len() - 1].is_ascii_alphanumeric()
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

/// Generates a stable HTTPS URI from a machine-readable error code.
/// Conventional SCREAMING_SNAKE_CASE codes become kebab-case path segments.
pub fn problem_type(code: &str) -> String {
    type_for_domain(problem_domain(), code)
}

fn type_for_domain(domain: &str, code: &str) -> String {
    use std::fmt::Write as _;

    let mut uri = format!("https://{domain}/problems/");
    for byte in code.bytes() {
        match byte {
            b'A'..=b'Z' => uri.push(char::from(byte.to_ascii_lowercase())),
            b'a'..=b'z' | b'0'..=b'9' | b'-' => uri.push(char::from(byte)),
            b'_' => uri.push('-'),
            // Escape everything else, including slashes and dot segments.
            _ => write!(uri, "%{byte:02X}").expect("writing to a String cannot fail"),
        }
    }
    uri
}

/// The JSON representation of an RFC 9457 problem details object.
#[derive(Debug, Clone, Serialize)]
pub struct ProblemDetails {
    #[serde(rename = "type")]
    pub type_uri: String,
    pub title: String,
    #[serde(serialize_with = "serialize_status")]
    pub status: StatusCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    #[serde(flatten)]
    extensions: BTreeMap<String, Value>,
}

fn serialize_status<S: Serializer>(status: &StatusCode, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_u16(status.as_u16())
}

impl ProblemDetails {
    /// A named problem type generated from an application error code.
    pub fn new(code: &str, title: impl Into<String>, status: StatusCode) -> Self {
        Self::with_type(problem_type(code), title, status)
    }

    /// A problem with an explicitly chosen type URI.
    pub fn with_type(
        type_uri: impl Into<String>,
        title: impl Into<String>,
        status: StatusCode,
    ) -> Self {
        Self {
            type_uri: type_uri.into(),
            title: title.into(),
            status,
            detail: None,
            instance: None,
            extensions: BTreeMap::new(),
        }
    }

    /// A generic HTTP problem with no application-specific details.
    pub fn about_blank(status: StatusCode) -> Self {
        Self::with_type(
            "about:blank",
            status.canonical_reason().unwrap_or("HTTP error"),
            status,
        )
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn with_instance(mut self, instance: impl Into<String>) -> Self {
        self.instance = Some(instance.into());
        self
    }

    /// Inserts a problem-specific JSON member, rejecting reserved RFC names.
    pub fn insert_extension(
        &mut self,
        name: impl Into<String>,
        value: Value,
    ) -> Result<Option<Value>, ProblemExtensionError> {
        let name = name.into();
        if matches!(
            name.as_str(),
            "type" | "title" | "status" | "detail" | "instance"
        ) {
            return Err(ProblemExtensionError);
        }
        Ok(self.extensions.insert(name, value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProblemExtensionError;

impl fmt::Display for ProblemExtensionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("extension name is reserved by RFC 9457")
    }
}

impl std::error::Error for ProblemExtensionError {}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn default_domain_and_code() {
        assert_eq!(problem_domain(), "bitshift.systems");
        assert_eq!(
            problem_type("INVALID_UUID"),
            "https://bitshift.systems/problems/invalid-uuid"
        );
        assert_eq!(
            type_for_domain("example.com", "../bad/thing"),
            "https://example.com/problems/%2E%2E%2Fbad%2Fthing"
        );
        assert_eq!(
            set_problem_domain("other.example"),
            Err(ProblemDomainError::AlreadyConfigured)
        );
    }

    #[test]
    fn rejects_invalid_domains() {
        for invalid in [
            "",
            "http://example.com",
            "example.com/path",
            "example.com:123",
            "-example.com",
            "example..com",
            "a@b.com",
        ] {
            assert_eq!(
                set_problem_domain(invalid),
                Err(ProblemDomainError::InvalidDomain)
            );
        }
    }

    #[test]
    fn serialize_problem_and_extension() {
        let mut problem = ProblemDetails::new("BAD_INPUT", "Bad input", StatusCode::BAD_REQUEST)
            .with_detail("Invalid name");
        problem
            .insert_extension("errors", json!([{"pointer": "#/name"}]))
            .unwrap();
        assert_eq!(
            problem.insert_extension("type", json!("bad")),
            Err(ProblemExtensionError)
        );
        assert_eq!(
            serde_json::to_value(problem).unwrap(),
            json!({"type": "https://bitshift.systems/problems/bad-input", "title": "Bad input", "status": 400, "detail": "Invalid name", "errors": [{"pointer": "#/name"}]})
        );
    }
}
