#![cfg(feature = "http")]

use bitkit_result::{Error, ProblemDomainError, StatusCode, domain, problem_type};

struct MissingUser;
impl Error for MissingUser {
    fn code(&self) -> &'static str {
        "USER_MISSING"
    }

    fn message(&self) -> String {
        "No user with ID 42".into()
    }

    fn status_code(&self) -> StatusCode {
        StatusCode::NOT_FOUND
    }
}

struct Internal;
impl Error for Internal {
    fn code(&self) -> &'static str {
        "DATABASE_ERROR"
    }

    fn message(&self) -> String {
        "Sensitive database failure".into()
    }
}

#[test]
fn application_configures_domain_before_generating_types() {
    domain!("api.example.com").unwrap();
    domain!("api.example.com").unwrap();
    assert_eq!(
        domain!("different.example"),
        Err(ProblemDomainError::AlreadyConfigured)
    );
    assert_eq!(
        problem_type("USER_MISSING"),
        "https://api.example.com/problems/user-missing"
    );

    let problem = MissingUser.problem();
    assert_eq!(problem.status, StatusCode::NOT_FOUND);
    assert_eq!(
        problem.type_uri,
        "https://api.example.com/problems/user-missing"
    );
    assert_eq!(problem.title, "Not Found");
    assert_eq!(problem.detail.as_deref(), Some("No user with ID 42"));

    let problem = Internal.problem();
    assert_eq!(problem.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(problem.type_uri, "about:blank");
    assert!(problem.detail.is_none());
}
