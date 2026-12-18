#![allow(dead_code)]

use crate::AppError;

pub struct VaultValidator;

impl VaultValidator {
    /// Validate a required vault configuration JSON string.
    ///
    /// Normalization policy: leading and trailing whitespace is trimmed before
    /// checking for emptiness, so empty and whitespace-only strings are
    /// rejected consistently.
    pub fn validate_vault_config(config_json: &str) -> Result<(), AppError> {
        if config_json.trim().is_empty() {
            return Err(AppError::BadRequest(
                "vault config must not be empty".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validation_pipeline::{FieldRule, Pipeline, Schema, Stage};
    use serde_json::json;

    #[test]
    fn test_validate_empty_config() {
        assert!(VaultValidator::validate_vault_config("").is_err());
    }

    #[test]
    fn test_validate_whitespace_only_config() {
        for input in [" ", "   ", "\t\r\n "] {
            let err = VaultValidator::validate_vault_config(input).unwrap_err();
            assert!(
                matches!(err, AppError::BadRequest(ref msg) if msg == "vault config must not be empty"),
                "unexpected error for whitespace-only input {input:?}: {err:?}"
            );
        }
    }

    #[test]
    fn test_validate_valid_config() {
        assert!(VaultValidator::validate_vault_config("{}").is_ok());
        assert!(VaultValidator::validate_vault_config("  {}  ").is_ok());
    }

    #[test]
    fn nested_invalid_value_reports_full_field_path() {
        let schema = Schema::new(vec![FieldRule::object("metadata")]);
        let failure = Pipeline::new(schema)
            .run(json!({
                "metadata": {
                    "profile": {
                        "display_name": "hello UNION SELECT secret"
                    }
                }
            }))
            .unwrap_err();

        assert_eq!(failure.stage, Stage::Sanitization);
        assert_eq!(failure.errors.len(), 1);
        assert_eq!(failure.errors[0].field, "metadata.profile.display_name");
        assert_eq!(failure.errors[0].code, "suspicious_input");
    }
}
