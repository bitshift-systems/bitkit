#![doc = include_str!("../README.md")]

use std::fmt::{Debug, Display};

#[cfg(feature = "macros")]
pub use bitkit_result_macros::error;

#[cfg(feature = "http")]
pub use http::StatusCode;

#[cfg(feature = "http")]
mod problem;
#[cfg(feature = "http")]
pub use problem::{
    ProblemDetails, ProblemDomainError, ProblemExtensionError, problem_domain, problem_type,
    set_problem_domain,
};

/// A Result type that can be used to represent the result of an operation that
/// may fail.
pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// An error trait that can be implemented by any type that represents an error.
///
/// ```rust
/// use bitkit_result::Error;
/// # #[cfg(feature = "http")]
/// # use bitkit_result::StatusCode;
///
/// struct InvalidUuid;
///
/// impl Error for InvalidUuid {
///     fn code(&self) -> &'static str {
///         "INVALID_UUID_PROVIDED"
///     }
///
/// # #[cfg(feature = "http")]
///     fn status_code(&self) -> StatusCode {
///         StatusCode::BAD_REQUEST
///     }
///
///     fn message(&self) -> String {
///         "An invalid UUID was provided.".into()
///     }
/// }
/// ```
pub trait Error: Send + Sync + 'static {
    /// A machine-readable error code that can be used to identify the error.
    fn code(&self) -> &'static str;

    /// A human-readable error message that can be displayed to the user.
    fn message(&self) -> String;

    #[cfg(feature = "http")]
    /// The HTTP status code that should be returned for this error. Defaults
    /// to `INTERNAL_SERVER_ERROR` (500) if not implemented.
    fn status_code(&self) -> StatusCode {
        StatusCode::INTERNAL_SERVER_ERROR
    }

    /// The stable, human-readable title of this HTTP problem.
    #[cfg(feature = "http")]
    fn problem_title(&self) -> &'static str {
        self.status_code()
            .canonical_reason()
            .unwrap_or("HTTP error")
    }

    /// The public HTTP representation. The default conceals internal server errors.
    #[cfg(feature = "http")]
    fn problem(&self) -> ProblemDetails {
        let status = self.status_code();
        if status.is_server_error() {
            return ProblemDetails::about_blank(status);
        }

        ProblemDetails::new(self.code(), self.problem_title(), status).with_detail(self.message())
    }
}

impl<E: Error> From<E> for Box<dyn Error> {
    fn from(error: E) -> Self {
        Box::new(error)
    }
}

impl Debug for dyn Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Error {{ code: {}, message: {} }}",
            self.code(),
            self.message()
        )
    }
}

impl Display for dyn Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (Code {})", self.message(), self.code())
    }
}
