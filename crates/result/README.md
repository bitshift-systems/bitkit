# `bitkit-result`

An error handling toolkit.

```rust
#[bitkit_result::error {
    code = "INVALID_UUID",
    message = "Invalid UUID provided: {0}",
}]
pub struct InvalidUuidError(String);
```

`code` is optional, and defaults to the type's name in `SCREAMING_SNAKE_CASE`
without its `Error` suffix (`INVALID_UUID` above). Messages can reference
fields by position (`{0}`) or by name (`{id}`), with the usual format specs.

## Enums

Enums take an `#[error(..)]` on each variant. Default codes are prefixed with
the enum's name, so `UserError::Banned` becomes `USER_BANNED`.

```rust
#[bitkit_result::error]
pub enum UserError {
    #[error(code = "USER_MISSING", message = "No user with ID {id}")]
    NotFound { id: u64 },
    #[error(message = "User banned until {0}")]
    Banned(String),
}
```

## Wrapping other errors

Mark a field with `#[from]` to generate a `From` impl for it, so `?` converts
the wrapped error for you. The marked field must be the only field in its
struct or variant.

```rust
#[bitkit_result::error]
pub enum ConfigError {
    #[error(message = "Couldn't read config: {0}")]
    Io(#[from] std::io::Error),
    #[error(message = "Invalid port: {source}")]
    Port {
        #[from]
        source: std::num::ParseIntError,
    },
}

fn parse_port(s: &str) -> Result<u16, ConfigError> {
    Ok(s.parse()?)
}
```

`?` only converts once, so in a function returning `bitkit_result::Result<T>`,
convert to your error type first: `.map_err(ConfigError::from)?`.

## HTTP support

The crate has support for HTTP status codes & metadata, too, if you enable the
`http` feature. Errors without a `status_code` return `500 Internal Server
Error`.

```rust
# #[cfg(feature = "http")]
#[bitkit_result::error {
    code = "INVALID_UUID",
    message = "Invalid UUID provided: {0}",
    status_code = BAD_REQUEST,
}]
pub struct InvalidUuidError(String);
```

On enums, a `status_code` on the enum itself is the default for every variant,
and a variant's own `status_code` overrides it.

```rust
# #[cfg(feature = "http")]
#[bitkit_result::error { status_code = BAD_REQUEST }]
pub enum UserError {
    #[error(message = "No user with ID {id}", status_code = NOT_FOUND)]
    NotFound { id: u64 },
    #[error(message = "User banned until {0}", status_code = FORBIDDEN)]
    Banned(String),
    #[error(message = "Username is too long")] // 400, from the enum
    UsernameTooLong,
}
```
