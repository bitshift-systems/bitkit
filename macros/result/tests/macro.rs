use bitkit_result::{Error, error};

#[error {
    code = "INVALID_UUID_PROVIDED",
    message = "An invalid UUID was provided: {0}",
    status_code = BAD_REQUEST,
}]
struct InvalidUuid(String);

#[test]
fn test_invalid_uuid_error() {
    let uuid = "not-a-uuid".to_string();
    let error = InvalidUuid(uuid.clone());
    assert_eq!(error.code(), "INVALID_UUID_PROVIDED");
    assert_eq!(error.message(), format!("An invalid UUID was provided: {uuid}"));
    #[cfg(feature = "http")]
    assert_eq!(error.status_code(), bitkit_result::StatusCode::BAD_REQUEST);
}
