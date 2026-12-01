use std::{borrow::Cow, ops::Not};

use crate::rule_error::RuleError;

pub struct Field {
    pub name: &'static str,
    pub label: Cow<'static, str>,
}

pub trait Rule<T: ?Sized> {
    fn check(&self, value: &T, field: &Field)
    -> impl Future<Output = Result<(), RuleError>> + Send;
}

pub struct RequiredRule;
impl<S> Rule<S> for RequiredRule
where
    S: ToString + Send + Sync,
{
    async fn check(&self, value: &S, field: &Field) -> Result<(), RuleError> {
        value
            .to_string()
            .trim()
            .is_empty()
            .not()
            .ok_or_else(|| RuleError::invalid(format!("{} is required.", field.label)))
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    #[tokio::test]
    async fn test_required_rule() {
        let valid = "valid string";
        let invalid = "   ";
        let also_invalid = "".to_string();

        let field = Field {
            name: "username",
            label: Cow::from("Username"),
        };

        assert_matches!(RequiredRule.check(&valid, &field).await, Ok(()));
        assert_matches!(
            RequiredRule.check(&invalid, &field).await,
            Err(RuleError::Invalid(_))
        );
        assert_matches!(
            RequiredRule.check(&also_invalid, &field).await,
            Err(RuleError::Invalid(_))
        );
    }
}
