use std::fmt::{Debug, Display};

#[cfg(feature = "http")]
pub use http::StatusCode;

/// A Result type that can be used to represent the result of an operation that
/// may fail.
pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// An error trait that can be implemented by any type that represents an error.
///
/// ```rust
/// use bitkit::result::{Error, StatusCode};
///
/// struct InvalidUuid;
///
/// impl Error for InvalidUuid {
///     fn code(&self) -> &str {
///         "INVALID_UUID_PROVIDED"
///     }
///
///     fn status_code(&self) -> StatusCode {
///         SatusCode::BAD_REQUEST
///     }
///
///     fn message(&self) -> String {
///         "An invalid UUID was provided.".into()
///     }
/// }
/// ```
pub trait Error {
    /// A machine-readable error code that can be used to identify the error.
    fn code(&self) -> &'static str;

    /// A human-readable error message that can be displayed to the user.
    fn message(&self) -> String;

    /// The HTTP status code that should be returned for this error.
    #[cfg(feature = "http")]
    fn status_code(&self) -> http::StatusCode;
}

impl Debug for dyn Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Error {{ code: {}, message: {} }}", self.code(), self.message())
    }
}

impl Display for dyn Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (Code {})", self.message(), self.code())
    }
}
