# `bitkit-validation`

Small, synchronous rules for validating request data and collecting field-level
failures. Keep I/O checks such as user uniqueness in application services.

```rust
use bitkit_validation::{Validate, ValidationErrors, Violation, rule};

struct CreateUserRequest {
    username: String,
    password: String,
}

impl Validate for CreateUserRequest {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::default();

        if !rule::required(&self.username) {
            errors.push(Violation::field(
                "username",
                "required",
                "Username is required.",
            ));
        }

        if !rule::min_length(&self.password, 8) {
            errors.push(Violation::field(
                "password",
                "min-length",
                "Password must contain at least eight characters.",
            ));
        }

        errors.finish()
    }
}
```

With the `http` feature, the aggregate implements Bitkit's RFC 9457
problem representation, as a 422 response with an `errors` extension.
Every violation contains a JSON Pointer URI fragment, stable rule code, and
human-readable detail. For nested properties, supply a pre-encoded fragment
with `Violation::new("#/profile/name", ...)`.
