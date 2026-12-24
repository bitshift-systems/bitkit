use bitkit_result::Error;

/// An individual input failure. `pointer` identifies the location using a
/// JSON Pointer URI fragment (for example `#/profile/name`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "http", derive(serde::Serialize))]
pub struct Violation {
    pub pointer: String,
    pub code: &'static str,
    pub detail: String,
}

impl Violation {
    /// Construct a violation with an explicit JSON Pointer URI fragment.
    pub fn new(pointer: impl Into<String>, code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            pointer: pointer.into(),
            code,
            detail: detail.into(),
        }
    }

    /// Construct a violation on a top-level property, escaping JSON Pointer
    /// tokens and percent-encoding the URI fragment.
    pub fn field(field: &str, code: &'static str, detail: impl Into<String>) -> Self {
        use std::fmt::Write as _;

        let token = field.replace('~', "~0").replace('/', "~1");
        let mut pointer = String::from("#/");
        for byte in token.bytes() {
            match byte {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    pointer.push(char::from(byte));
                }
                _ => write!(pointer, "%{byte:02X}").expect("writing to a String cannot fail"),
            }
        }
        Self::new(pointer, code, detail)
    }
}

/// All input violations found in one validation pass.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationErrors(Vec<Violation>);

impl ValidationErrors {
    pub fn push(&mut self, violation: Violation) {
        self.0.push(violation);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn violations(&self) -> &[Violation] {
        &self.0
    }

    /// Return success if no violations were collected.
    pub fn finish(self) -> Result<(), Self> {
        if self.is_empty() { Ok(()) } else { Err(self) }
    }
}

impl Error for ValidationErrors {
    fn code(&self) -> &'static str {
        "VALIDATION_ERROR"
    }

    fn message(&self) -> String {
        "Validation failed".into()
    }

    #[cfg(feature = "http")]
    fn status_code(&self) -> bitkit_result::StatusCode {
        bitkit_result::StatusCode::UNPROCESSABLE_ENTITY
    }

    #[cfg(feature = "http")]
    fn problem(&self) -> bitkit_result::ProblemDetails {
        let mut problem =
            bitkit_result::ProblemDetails::new(self.code(), self.message(), self.status_code());
        // Violation only contains strings and this key is not reserved.
        problem
            .insert_extension("errors", serde_json::json!(self.0))
            .expect("errors is a non-reserved extension");
        problem
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_names_are_escaped() {
        assert_eq!(
            Violation::field("a/~ b#é", "required", "Missing").pointer,
            "#/a~1~0%20b%23%C3%A9"
        );
    }

    #[test]
    fn finish_collects_all_violations() {
        assert_eq!(ValidationErrors::default().finish(), Ok(()));
        let mut errors = ValidationErrors::default();
        errors.push(Violation::field(
            "username",
            "required",
            "Username is required",
        ));
        errors.push(Violation::field(
            "password",
            "min-length",
            "Password too short",
        ));
        assert_eq!(errors.finish().unwrap_err().violations().len(), 2);
    }

    #[cfg(feature = "http")]
    #[test]
    fn aggregate_problem() {
        let mut errors = ValidationErrors::default();
        errors.push(Violation::field(
            "username",
            "required",
            "Username is required",
        ));
        errors.push(Violation::new(
            "#/profile/name",
            "required",
            "Name is required",
        ));
        assert_eq!(
            serde_json::to_value(errors.problem()).unwrap(),
            serde_json::json!({
                "type": "https://bitshift.systems/problems/validation-error",
                "title": "Validation failed",
                "status": 422,
                "errors": [
                    {"pointer": "#/username", "code": "required", "detail": "Username is required"},
                    {"pointer": "#/profile/name", "code": "required", "detail": "Name is required"}
                ]
            })
        );
    }
}
