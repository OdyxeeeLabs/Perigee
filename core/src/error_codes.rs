use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use utoipa::ToSchema;

/// Structured, machine-readable error codes for the Perigee platform.
///
/// Enables frontend clients, SDKs, and API consumers to programmatically map
/// error conditions to user-friendly messages, localized alerts, and specific
/// recovery workflows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    // ── Authentication & Authorization (401 / 403) ───────────────────────────
    Unauthorized,
    Forbidden,
    InvalidApiKey,
    TokenExpired,
    InvalidSignature,
    ManagerNotFound,
    PolicyExpired,

    // ── Client Input & Request Validation (400 / 422) ────────────────────────
    BadRequest,
    InvalidInput,
    InvalidJson,
    InvalidContractId,
    InvalidWasm,
    InvalidParameters,
    InvalidBase64,
    InvalidXdr,
    PayloadTooLarge,
    UnsupportedMediaType,
    NotAcceptable,
    ParseError,
    ValidationFailed,

    // ── Resource Lifecycle & Conflict (404 / 409 / 429) ──────────────────────
    NotFound,
    VaultNotFound,
    ManagerAlreadyExists,
    JobNotFound,
    JobCannotBeCancelled,
    ReconciliationNotFound,
    AlreadyExists,
    Conflict,
    StateMismatch,
    RateLimitExceeded,
    TooManyRequests,
    CircuitBreakerOpen,

    // ── Blockchain / Soroban / Simulation (400 / 500 / 502 / 504) ────────────
    SimulationFailed,
    ContractExecutionFailed,
    NodeError,
    RpcNodeError,
    RpcRequestFailed,
    RpcTimeout,
    NodeTimeout,
    NoHealthyRpcProviders,
    LocalUnavailable,
    ConsensusMismatch,
    InsufficientConsensus,
    InsufficientBalance,
    InsufficientLiquidity,
    InsufficientShares,
    InsufficientAllowance,
    SlippageExceeded,
    InvalidFee,
    OracleNotConfigured,
    InvalidOraclePrice,
    ContractPaused,

    // ── Server & Infrastructure (500 / 503) ──────────────────────────────────
    InternalServerError,
    DatabaseError,
    NetworkError,
    IoError,
    SerializationError,
    ServiceUnavailable,
    ConfigurationError,
    ReconciliationFailed,
    MethodNotAllowed,
    UnsupportedApiVersion,
    RequestBodyReadFailed,
}

impl ErrorCode {
    /// Return the canonical UPPER_SNAKE_CASE string identifier for this error code.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Unauthorized => "UNAUTHORIZED",
            Self::Forbidden => "FORBIDDEN",
            Self::InvalidApiKey => "INVALID_API_KEY",
            Self::TokenExpired => "TOKEN_EXPIRED",
            Self::InvalidSignature => "INVALID_SIGNATURE",
            Self::ManagerNotFound => "MANAGER_NOT_FOUND",
            Self::PolicyExpired => "POLICY_EXPIRED",

            Self::BadRequest => "BAD_REQUEST",
            Self::InvalidInput => "INVALID_INPUT",
            Self::InvalidJson => "INVALID_JSON",
            Self::InvalidContractId => "INVALID_CONTRACT_ID",
            Self::InvalidWasm => "INVALID_WASM",
            Self::InvalidParameters => "INVALID_PARAMETERS",
            Self::InvalidBase64 => "INVALID_BASE64",
            Self::InvalidXdr => "INVALID_XDR",
            Self::PayloadTooLarge => "PAYLOAD_TOO_LARGE",
            Self::UnsupportedMediaType => "UNSUPPORTED_MEDIA_TYPE",
            Self::NotAcceptable => "NOT_ACCEPTABLE",
            Self::ParseError => "PARSE_ERROR",
            Self::ValidationFailed => "VALIDATION_FAILED",

            Self::NotFound => "NOT_FOUND",
            Self::VaultNotFound => "VAULT_NOT_FOUND",
            Self::ManagerAlreadyExists => "MANAGER_ALREADY_EXISTS",
            Self::JobNotFound => "JOB_NOT_FOUND",
            Self::JobCannotBeCancelled => "JOB_CANNOT_BE_CANCELLED",
            Self::ReconciliationNotFound => "RECONCILIATION_NOT_FOUND",
            Self::AlreadyExists => "ALREADY_EXISTS",
            Self::Conflict => "CONFLICT",
            Self::StateMismatch => "STATE_MISMATCH",
            Self::RateLimitExceeded => "RATE_LIMIT_EXCEEDED",
            Self::TooManyRequests => "TOO_MANY_REQUESTS",
            Self::CircuitBreakerOpen => "CIRCUIT_BREAKER_OPEN",

            Self::SimulationFailed => "SIMULATION_FAILED",
            Self::ContractExecutionFailed => "CONTRACT_EXECUTION_FAILED",
            Self::NodeError => "NODE_ERROR",
            Self::RpcNodeError => "RPC_NODE_ERROR",
            Self::RpcRequestFailed => "RPC_REQUEST_FAILED",
            Self::RpcTimeout => "RPC_TIMEOUT",
            Self::NodeTimeout => "NODE_TIMEOUT",
            Self::NoHealthyRpcProviders => "NO_HEALTHY_RPC_PROVIDERS",
            Self::LocalUnavailable => "LOCAL_UNAVAILABLE",
            Self::ConsensusMismatch => "CONSENSUS_MISMATCH",
            Self::InsufficientConsensus => "INSUFFICIENT_CONSENSUS",
            Self::InsufficientBalance => "INSUFFICIENT_BALANCE",
            Self::InsufficientLiquidity => "INSUFFICIENT_LIQUIDITY",
            Self::InsufficientShares => "INSUFFICIENT_SHARES",
            Self::InsufficientAllowance => "INSUFFICIENT_ALLOWANCE",
            Self::SlippageExceeded => "SLIPPAGE_EXCEEDED",
            Self::InvalidFee => "INVALID_FEE",
            Self::OracleNotConfigured => "ORACLE_NOT_CONFIGURED",
            Self::InvalidOraclePrice => "INVALID_ORACLE_PRICE",
            Self::ContractPaused => "CONTRACT_PAUSED",

            Self::InternalServerError => "INTERNAL_SERVER_ERROR",
            Self::DatabaseError => "DATABASE_ERROR",
            Self::NetworkError => "NETWORK_ERROR",
            Self::IoError => "IO_ERROR",
            Self::SerializationError => "SERIALIZATION_ERROR",
            Self::ServiceUnavailable => "SERVICE_UNAVAILABLE",
            Self::ConfigurationError => "CONFIGURATION_ERROR",
            Self::ReconciliationFailed => "RECONCILIATION_FAILED",
            Self::MethodNotAllowed => "METHOD_NOT_ALLOWED",
            Self::UnsupportedApiVersion => "UNSUPPORTED_API_VERSION",
            Self::RequestBodyReadFailed => "REQUEST_BODY_READ_FAILED",
        }
    }

    /// Map the error code to its standard HTTP [`StatusCode`].
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::Unauthorized
            | Self::InvalidApiKey
            | Self::TokenExpired
            | Self::InvalidSignature => StatusCode::UNAUTHORIZED,

            Self::Forbidden | Self::PolicyExpired => StatusCode::FORBIDDEN,

            Self::BadRequest
            | Self::InvalidInput
            | Self::InvalidJson
            | Self::InvalidContractId
            | Self::InvalidWasm
            | Self::InvalidParameters
            | Self::InvalidBase64
            | Self::InvalidXdr
            | Self::ParseError
            | Self::ValidationFailed
            | Self::SimulationFailed
            | Self::ContractExecutionFailed
            | Self::NodeError
            | Self::RpcNodeError
            | Self::InsufficientBalance
            | Self::InsufficientLiquidity
            | Self::InsufficientShares
            | Self::InsufficientAllowance
            | Self::SlippageExceeded
            | Self::InvalidFee
            | Self::JobCannotBeCancelled
            | Self::ContractPaused => StatusCode::BAD_REQUEST,

            Self::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::UnsupportedMediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::NotAcceptable => StatusCode::NOT_ACCEPTABLE,

            Self::NotFound => StatusCode::NOT_FOUND,
            Self::AlreadyExists | Self::Conflict | Self::StateMismatch => StatusCode::CONFLICT,
            Self::RequestBodyReadFailed | Self::UnsupportedApiVersion => StatusCode::BAD_REQUEST,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,

            Self::NotFound
            | Self::ManagerNotFound
            | Self::VaultNotFound
            | Self::JobNotFound
            | Self::ReconciliationNotFound => StatusCode::NOT_FOUND,
            Self::AlreadyExists
            | Self::ManagerAlreadyExists
            | Self::Conflict
            | Self::StateMismatch => StatusCode::CONFLICT,
            Self::RateLimitExceeded | Self::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,

            Self::RpcTimeout | Self::NodeTimeout => StatusCode::GATEWAY_TIMEOUT,
            Self::ServiceUnavailable
            | Self::CircuitBreakerOpen
            | Self::NoHealthyRpcProviders => StatusCode::SERVICE_UNAVAILABLE,

            Self::InternalServerError
            | Self::DatabaseError
            | Self::NetworkError
            | Self::IoError
            | Self::SerializationError
            | Self::ConfigurationError
            | Self::ReconciliationFailed
            | Self::LocalUnavailable
            | Self::ConsensusMismatch
            | Self::InsufficientConsensus
            | Self::RpcRequestFailed
            | Self::OracleNotConfigured
            | Self::InvalidOraclePrice => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn legacy_code(&self) -> ErrorCode {
        crate::namespaced_errors::legacy_code(*self)
    }

    pub fn is_sensitive(&self) -> bool {
        matches!(
            *self,
            Self::InternalServerError
                | Self::InvalidApiKey
                | Self::InvalidSignature
                | Self::CircuitBreakerOpen
                | Self::NoHealthyRpcProviders
                | Self::RpcTimeout
                | Self::NodeTimeout
                | Self::DatabaseError
                | Self::NetworkError
                | Self::IoError
                | Self::SerializationError
                | Self::ConfigurationError
                | Self::ReconciliationFailed
                | Self::RpcRequestFailed
                | Self::LocalUnavailable
                | Self::ConsensusMismatch
                | Self::InsufficientConsensus
                | Self::OracleNotConfigured
                | Self::InvalidOraclePrice
        )
    }
}

impl FromStr for ErrorCode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        serde_json::from_value(serde_json::Value::String(
            value.trim().to_ascii_uppercase(),
        ))
        .map_err(|_| format!("unknown error code: {value}"))
    }
}

impl TryFrom<&str> for ErrorCode {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<ErrorCode> for StatusCode {
    fn from(code: ErrorCode) -> Self {
        code.status_code()
    }
}

impl From<&ErrorCode> for StatusCode {
    fn from(code: &ErrorCode) -> Self {
        code.status_code()
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Standard structured JSON error response envelope.
///
/// Contains machine-readable `code`, human-readable `message`, and optional
/// `details` payload, as well as an `error` alias for backwards compatibility.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
pub struct ErrorResponse {
    /// Machine-readable error code string (e.g. "BAD_REQUEST", "INVALID_WASM")
    pub code: String,
    /// Human-readable error message
    pub message: String,
    /// Structured context details or field errors (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
    /// Error code alias for backwards compatibility with legacy clients
    pub error: String,
}

impl ErrorResponse {
    /// Create a new error response with no extra details.
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        let code_str = code.into();
        Self {
            error: code_str.clone(),
            code: code_str,
            message: message.into(),
            details: None,
        }
    }

    /// Create an error response with structured context details.
    pub fn with_details(
        code: impl Into<String>,
        message: impl Into<String>,
        details: impl Into<serde_json::Value>,
    ) -> Self {
        let code_str = code.into();
        Self {
            error: code_str.clone(),
            code: code_str,
            message: message.into(),
            details: Some(details.into()),
        }
    }

    /// Create an error response from an [`ErrorCode`].
    pub fn from_error_code(code: ErrorCode, message: impl Into<String>) -> Self {
        Self::new(code.as_str(), message)
    }

    pub fn from_error_code_with_legacy(
        code: ErrorCode,
        legacy_code: ErrorCode,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.as_str().to_string(),
            error: legacy_code.as_str().to_string(),
            message: message.into(),
            details: None,
        }
    }

    /// Create an error response from an [`ErrorCode`] with structured details.
    pub fn from_error_code_with_details(
        code: ErrorCode,
        message: impl Into<String>,
        details: impl Into<serde_json::Value>,
    ) -> Self {
        Self::with_details(code.as_str(), message, details)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_code_status_mapping() {
        assert_eq!(StatusCode::from(ErrorCode::Unauthorized), StatusCode::UNAUTHORIZED);
        assert_eq!(StatusCode::from(ErrorCode::Forbidden), StatusCode::FORBIDDEN);
        assert_eq!(StatusCode::from(ErrorCode::PolicyExpired), StatusCode::FORBIDDEN);
        assert_eq!(StatusCode::from(ErrorCode::BadRequest), StatusCode::BAD_REQUEST);
        assert_eq!(StatusCode::from(ErrorCode::InvalidWasm), StatusCode::BAD_REQUEST);
        assert_eq!(StatusCode::from(ErrorCode::NotFound), StatusCode::NOT_FOUND);
        assert_eq!(StatusCode::from(ErrorCode::Conflict), StatusCode::CONFLICT);
        assert_eq!(StatusCode::from(ErrorCode::TooManyRequests), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(StatusCode::from(ErrorCode::InternalServerError), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(StatusCode::from(ErrorCode::ServiceUnavailable), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(StatusCode::from(ErrorCode::RpcTimeout), StatusCode::GATEWAY_TIMEOUT);
    }

    #[test]
    fn test_error_response_serialization() {
        let resp = ErrorResponse::from_error_code_with_details(
            ErrorCode::InvalidWasm,
            "Invalid WASM format",
            serde_json::json!({ "field": "bytecode", "reason": "corrupted header" }),
        );

        let json_str = serde_json::to_string(&resp).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(value["code"], "INVALID_WASM");
        assert_eq!(value["error"], "INVALID_WASM");
        assert_eq!(value["message"], "Invalid WASM format");
        assert_eq!(value["details"]["field"], "bytecode");
        assert_eq!(value["details"]["reason"], "corrupted header");
    }

    #[test]
    fn test_error_response_without_details() {
        let resp = ErrorResponse::from_error_code(ErrorCode::NotFound, "Vault not found");
        let json_str = serde_json::to_string(&resp).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(value["code"], "NOT_FOUND");
        assert_eq!(value["message"], "Vault not found");
        assert!(value.get("details").is_none() || value["details"].is_null());
    }

    #[test]
    fn test_app_error_maps_to_stable_public_code() {
        use crate::AppError;

        let cases = [
            (
                AppError::NotFound("vault 123 not found".to_string()),
                AppError::NotFound("reworded missing resource message".to_string()),
                ErrorCode::NotFound,
                "NOT_FOUND",
            ),
            (
                AppError::PolicyExpired("policy expired at 2026-01-01T00:00:00Z".to_string()),
                AppError::PolicyExpired("authorization window closed".to_string()),
                ErrorCode::PolicyExpired,
                "POLICY_EXPIRED",
            ),
            (
                AppError::Unauthorized("missing bearer token".to_string()),
                AppError::Unauthorized("credentials rejected".to_string()),
                ErrorCode::Unauthorized,
                "UNAUTHORIZED",
            ),
            (
                AppError::Internal("database connection refused".to_string()),
                AppError::Internal("unexpected backend failure".to_string()),
                ErrorCode::InternalServerError,
                "INTERNAL_SERVER_ERROR",
            ),
            (
                AppError::with_code(ErrorCode::InvalidWasm, "corrupted wasm header"),
                AppError::with_code(ErrorCode::InvalidWasm, "different wording for bad bytecode"),
                ErrorCode::InvalidWasm,
                "INVALID_WASM",
            ),
        ];

        for (first, reworded, expected_code, expected_public_code) in cases {
            assert_eq!(first.error_code(), expected_code);
            assert_eq!(reworded.error_code(), expected_code);
            assert_eq!(first.error_code().as_str(), expected_public_code);
            assert_eq!(reworded.error_code().as_str(), expected_public_code);

            let first_resp = ErrorResponse::from_error_code(first.error_code(), first.to_string());
            let reworded_resp =
                ErrorResponse::from_error_code(reworded.error_code(), reworded.to_string());

            assert_eq!(first_resp.code, expected_public_code);
            assert_eq!(reworded_resp.code, expected_public_code);
            assert_eq!(first_resp.code, reworded_resp.code);
        }
    }
}
