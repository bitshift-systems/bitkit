#![cfg(all(feature = "http", feature = "validation"))]

use bitkit::{
    result::{Error, StatusCode},
    validation::{ValidationErrors, Violation},
};

#[test]
fn facade_customizes_error_and_validation_problem_types() {
    bitkit::result::domain!("tactica.example").unwrap();

    #[bitkit::result::error(
        message = "The user is missing",
        title = "Missing user",
        status_code = NOT_FOUND,
    )]
    struct UserMissing;

    let problem = UserMissing.problem();
    assert_eq!(
        problem.type_uri,
        "https://tactica.example/problems/user-missing"
    );
    assert_eq!(problem.status, StatusCode::NOT_FOUND);

    let mut errors = ValidationErrors::default();
    errors.push(Violation::field(
        "username",
        "required",
        "Username is required",
    ));
    let problem = errors.problem();
    assert_eq!(
        problem.type_uri,
        "https://tactica.example/problems/validation-error"
    );
    assert_eq!(problem.status, StatusCode::UNPROCESSABLE_ENTITY);
}
