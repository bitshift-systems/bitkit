# `bitkit-validation`

## Example

```rust
use bitkit_validation::validated;

#[validated]
struct CreateUserRequest {
    #[validate(required)]
    pub username: String,

    #[validate(required)]
    pub password: String,
}

let input = CreateUserRequest {
    username: "",
    password: "P4ssw0rd!!",
}

input.validate().await?;
// ValidationError[RuleError::Invalid("Username is required.")]
```
