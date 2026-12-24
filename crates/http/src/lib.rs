#![doc = include_str!("../README.md")]

//! HTTP integration for Bitkit, including RFC 9457 error responses.

use axum::{
    Json,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use bitkit_result::Error;

/// An HTTP-facing wrapper for an application error.
///
/// The conversion accepts both concrete Bitkit errors and boxed errors, so
/// Axum handlers can use `?` with `bitkit_result::Result<T>`.
pub struct ApiError(pub Box<dyn Error>);

impl<E> From<E> for ApiError
where
    E: Into<Box<dyn Error>>,
{
    fn from(value: E) -> Self {
        Self(value.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let problem = self.0.problem();
        let mut response = (problem.status, Json(problem)).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::to_bytes, http::StatusCode};
    use bitkit_validation::{ValidationErrors, Violation};

    #[tokio::test]
    async fn validation_error_is_an_rfc_9457_response() {
        let mut errors = ValidationErrors::default();
        errors.push(Violation::field(
            "username",
            "required",
            "Username is required",
        ));

        let boxed: Box<dyn Error> = errors.into();
        let response = ApiError::from(boxed).into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({
                "type": "https://bitshift.systems/problems/validation-error",
                "title": "Validation failed",
                "status": 422,
                "errors": [{"pointer": "#/username", "code": "required", "detail": "Username is required"}]
            })
        );
    }

    #[tokio::test]
    async fn internal_errors_do_not_leak_details() {
        struct Internal;
        impl Error for Internal {
            fn code(&self) -> &'static str {
                "DB_ERROR"
            }
            fn message(&self) -> String {
                "secret connection string".into()
            }
        }

        let response = ApiError::from(Internal).into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({"type": "about:blank", "title": "Internal Server Error", "status": 500})
        );
    }
}
