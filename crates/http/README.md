# `bitkit-http`

Use `ApiError` in Axum handlers to render Bitkit errors as
[RFC 9457](https://www.rfc-editor.org/rfc/rfc9457.html) responses.

```rust
use bitkit_http::ApiError;
use bitkit_result::error;

#[error(message = "User does not exist", title = "User missing", status_code = NOT_FOUND)]
struct UserMissing;

async fn get_user() -> Result<(), ApiError> {
    Err(UserMissing)?
}
```

Clients receive the appropriate status, content type
`application/problem+json` and serialized problem details. Use
`bitkit_result::domain!("api.example.com")` at application startup to
configure your problem type namespace.
