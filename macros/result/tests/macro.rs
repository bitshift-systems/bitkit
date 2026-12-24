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
    assert_eq!(
        error.message(),
        format!("An invalid UUID was provided: {uuid}")
    );
    #[cfg(feature = "http")]
    assert_eq!(error.status_code(), bitkit_result::StatusCode::BAD_REQUEST);
}

#[error(status_code = BAD_REQUEST)]
#[derive(Debug)]
enum UserError {
    #[error(code = "USER_MISSING", message = "no user {id}", status_code = NOT_FOUND)]
    NotFound { id: u32 },
    #[error(message = "banned until {0} (reason: {1:?})", status_code = FORBIDDEN)]
    Banned(String, Option<String>),
    #[error(message = "user is a teapot {{really}}")]
    Teapot,
    #[error(message = "unused fields are fine")]
    Quiet { _a: u8, b: u8 },
}

#[error]
enum NoStatus {
    #[error(message = "plain")]
    Plain,
}

#[error]
enum Generic<T: std::fmt::Display + Send + Sync + 'static> {
    #[error(message = "got {0}")]
    Got(T),
}

#[test]
fn test_enum_codes_and_messages() {
    let nf = UserError::NotFound { id: 7 };
    assert_eq!(nf.code(), "USER_MISSING");
    assert_eq!(nf.message(), "no user 7");

    let banned = UserError::Banned("tuesday".into(), None);
    assert_eq!(banned.code(), "USER_BANNED");
    assert_eq!(banned.message(), "banned until tuesday (reason: None)");

    assert_eq!(UserError::Teapot.code(), "USER_TEAPOT");
    assert_eq!(UserError::Teapot.to_string(), "user is a teapot {really}");
    assert_eq!(UserError::Quiet { _a: 0, b: 0 }.code(), "USER_QUIET");

    assert_eq!(NoStatus::Plain.code(), "NO_STATUS_PLAIN");
    assert_eq!(Generic::Got(3).message(), "got 3");
}

#[test]
fn test_enum_status_codes() {
    use bitkit_result::StatusCode;

    assert_eq!(
        UserError::NotFound { id: 1 }.status_code(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        UserError::Banned(String::new(), None).status_code(),
        StatusCode::FORBIDDEN
    );
    // falls back to the enum-level default
    assert_eq!(UserError::Teapot.status_code(), StatusCode::BAD_REQUEST);
    // no status anywhere: trait default
    assert_eq!(
        NoStatus::Plain.status_code(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
}

#[test]
fn test_enum_question_mark() {
    fn f() -> bitkit_result::Result<()> {
        Err(UserError::Teapot)?
    }
    assert_eq!(f().unwrap_err().code(), "USER_TEAPOT");
}

#[error(message = "io failed: {0}")]
#[derive(Debug)]
struct IoError(#[from] std::io::Error);

#[error]
#[derive(Debug)]
enum ConfigError {
    #[error(message = "couldn't read config: {0}")]
    Io(#[from] std::io::Error),
    #[error(message = "bad port: {source}")]
    Port {
        #[from]
        source: std::num::ParseIntError,
    },
    #[error(message = "missing key {0}")]
    Missing(String),
}

#[test]
fn test_from_struct() {
    let err: IoError = std::io::Error::other("disk on fire").into();
    assert_eq!(err.code(), "IO");
    assert_eq!(err.message(), "io failed: disk on fire");
}

#[test]
fn test_from_enum_with_question_mark() {
    fn port(s: &str) -> Result<u16, ConfigError> {
        Ok(s.parse()?)
    }
    fn read() -> Result<(), ConfigError> {
        Err(std::io::Error::other("nope"))?
    }

    let err = port("eleventy").unwrap_err();
    assert_eq!(err.code(), "CONFIG_PORT");
    assert!(err.message().starts_with("bad port: "));
    assert_eq!(read().unwrap_err().message(), "couldn't read config: nope");
    assert_eq!(ConfigError::Missing("db".into()).code(), "CONFIG_MISSING");
}

#[error(status_code = BAD_REQUEST, title = "Invalid user")]
enum UserInputError {
    #[error(message = "name {0} is invalid")]
    Name(String),
    #[error(message = "email {0} is invalid", title = "Invalid email")]
    Email(String),
}

#[test]
fn generated_problem_details_and_title() {
    let name = UserInputError::Name("a".into()).problem();
    assert_eq!(
        name.type_uri,
        "https://bitshift.systems/problems/user-input-name"
    );
    assert_eq!(name.title, "Invalid user");
    assert_eq!(name.detail.as_deref(), Some("name a is invalid"));
    assert_eq!(
        UserInputError::Email("a".into()).problem().title,
        "Invalid email"
    );
    assert_eq!(UserError::NotFound { id: 1 }.problem().title, "Not Found");
}
