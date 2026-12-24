#![doc = include_str!("../README.md")]

//! Synchronous, transport-independent request validation.

pub mod rule;
pub mod rule_error;

pub use rule_error::{ValidationErrors, Violation};

pub trait Validate {
    fn validate(&self) -> Result<(), ValidationErrors>;
}
