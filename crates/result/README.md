# `bitkit-result`

An error handling toolkit.

```rust
#[bitkit_result::error {
    code = "INVALID_UUID",
    message = "Invalid UUID provided: {0}",
}]
pub struct InvalidUuidError(String);
```

## HTTP support

The crate has support for HTTP status codes & metadata, too, if you enable the
`http` feature.

```rust
# #[cfg(feature = "http")]
#[bitkit_result::error {
    code = "INVALID_UUID",
    message = "Invalid UUID provided: {0}",
    status_code = BAD_REQUEST,
}]
pub struct InvalidUuidError(String);
```
