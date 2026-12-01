use bitkit_result::{Error, error};

/// The error a rule returns: A rejected field, or a check that couldn't run.
#[error]
#[derive(Debug)]
pub enum RuleError {
    /// The field is invalid. The string is the message to show for the field.
    #[error(code = "INVALID_INPUT", message = "Invalid input: {0}")]
    Invalid(String),

    /// The check couldn't run because of a failure in the check's logic.
    #[error(code = "VALIDATION_FAILED", message = "Validation failed: {0}")]
    Failed(#[from] Box<dyn Error>),
}

impl RuleError {
    /// Returns an error that rejects the field with `message` as written.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}

#[derive(Debug, Default)]
pub struct ValidationErrors(Vec<RuleError>);

impl ValidationErrors {
    pub fn push(&mut self, error: RuleError) {
        self.0.push(error);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
