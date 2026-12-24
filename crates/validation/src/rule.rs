//! Small, pure checks for user input.

/// Whether the string contains at least one non-whitespace character.
pub fn required(value: &str) -> bool {
    !value.trim().is_empty()
}

/// Whether the string has at least the given number of Unicode scalar values.
pub fn min_length(value: &str, minimum: usize) -> bool {
    value.chars().count() >= minimum
}

/// Whether the string has at most the given number of Unicode scalar values.
pub fn max_length(value: &str, maximum: usize) -> bool {
    value.chars().count() <= maximum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_strings() {
        assert!(required("user"));
        assert!(!required("  "));
        assert!(!required(""));
    }

    #[test]
    fn length_counts_characters_not_utf8_bytes() {
        assert!(min_length("éé", 2));
        assert!(!min_length("éé", 3));
        assert!(max_length("éé", 2));
        assert!(!max_length("éé", 1));
    }
}
