use soroban_sdk::contracttype;

/// Errors that can occur during cross-chain payload verification.
///
/// Each variant's description names its failure category (integrity,
/// authentication, consensus, freshness, replay protection, routing, input,
/// availability, capacity, fees, liquidity, storage, authorization) so callers
/// can decide whether to retry, fix the payload, or surface the error.
///
/// The numeric codes returned by [`CrossChainError::as_u32`] are part of the
/// external interface and must not change; add new variants with new codes.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CrossChainError {
    /// Integrity: the payload's hash does not match the hash that was signed or
    /// submitted, so the payload may have been altered in transit. Code `1`.
    InvalidPayloadHash,
    /// Authentication: at least one signature does not verify against its
    /// claimed validator key. Code `2`.
    InvalidSignature,
    /// Consensus: fewer valid validator signatures were provided than the
    /// verification threshold requires. Code `3`.
    InsufficientSignatures,
    /// Authentication: signature checking failed for a reason not covered by a
    /// more specific signature error. Code `4`.
    SignatureVerificationFailed,
    /// Freshness: the payload's validity window has passed, so it can no longer be
    /// executed. Code `5`.
    PayloadExpired,
    /// Replay protection: this payload hash was already verified once and cannot
    /// be processed again. Code `6`.
    ReplayAttack,
    /// Configuration: the validator set is missing, empty or otherwise unusable for
    /// verification. Code `7`.
    InvalidValidatorSet,
    /// Authentication: a signature comes from a key that is not part of the active
    /// validator set. Code `8`.
    ValidatorNotInSet,
    /// Authorization: the caller is not allowed to execute this payload. Code `9`.
    UnauthorizedSender,
    /// Routing: the destination chain or recipient address in the payload is not
    /// valid. Code `10`.
    InvalidRecipient,
    /// Routing: the source chain ID is zero, not in the supported list, or the
    /// chain is marked inactive (see `ChainInfo::validate_source_chain`). Code `11`.
    UnknownSourceChain,
    /// Routing: the destination chain is known but cannot currently be reached.
    /// Code `12`.
    InaccessibleDestinationChain,
    /// Availability: the bridge between the source and destination chains is
    /// disabled or inactive. Code `13`.
    BridgeInactive,
    /// Input: the payload data is structurally invalid (missing or inconsistent
    /// fields). Code `14`.
    MalformedPayload,
    /// Input: the payload could not be encoded or decoded. Code `15`.
    EncodingError,
    /// Input: the requested operation is not supported by this contract. Code `16`.
    UnsupportedOperation,
    /// Execution: the gas limit supplied is too low to execute the payload.
    /// Code `17`.
    InsufficientGas,
    /// Input: the verification context is missing data needed to verify the
    /// payload. Code `18`.
    IncompleteVerificationContext,
    /// Replay protection: the payload's nonce has already been consumed. Code `19`.
    NonceAlreadyUsed,
    /// Freshness: the payload timestamp is too far in the past or the future to be
    /// accepted. Code `20`.
    InvalidTimestamp,
    /// Ordering: the payload's sequence number is not the next one expected.
    /// Code `21`.
    SequenceOutOfOrder,
    /// Availability: the contract is in maintenance mode and is not processing
    /// payloads. Code `22`.
    MaintenanceMode,
    /// Verification: a catch-all for verification failures not covered by a more
    /// specific variant. Code `23`.
    VerificationFailed,
    /// Capacity: too many payloads are pending verification; retry later.
    /// Code `24`.
    BacklogExceeded,
    /// Fees: the bridge fee attached to the payload is missing, too low or
    /// otherwise invalid. Code `25`.
    FeeValidationFailed,
    /// Liquidity: the liquidity pool cannot cover the transfer. Code `26`.
    LiquidityError,
    /// Storage: reading or writing contract storage failed. Code `27`.
    StorageError,
    /// Authorization: the caller lacks permission for this administrative or
    /// restricted operation. Code `28`.
    Unauthorized,
    /// Fallback for errors that fit no other category. Code `255`.
    Unknown,
}

impl CrossChainError {
    /// Convert error to a numeric code for external representation
    pub fn as_u32(&self) -> u32 {
        match self {
            Self::InvalidPayloadHash => 1,
            Self::InvalidSignature => 2,
            Self::InsufficientSignatures => 3,
            Self::SignatureVerificationFailed => 4,
            Self::PayloadExpired => 5,
            Self::ReplayAttack => 6,
            Self::InvalidValidatorSet => 7,
            Self::ValidatorNotInSet => 8,
            Self::UnauthorizedSender => 9,
            Self::InvalidRecipient => 10,
            Self::UnknownSourceChain => 11,
            Self::InaccessibleDestinationChain => 12,
            Self::BridgeInactive => 13,
            Self::MalformedPayload => 14,
            Self::EncodingError => 15,
            Self::UnsupportedOperation => 16,
            Self::InsufficientGas => 17,
            Self::IncompleteVerificationContext => 18,
            Self::NonceAlreadyUsed => 19,
            Self::InvalidTimestamp => 20,
            Self::SequenceOutOfOrder => 21,
            Self::MaintenanceMode => 22,
            Self::VerificationFailed => 23,
            Self::BacklogExceeded => 24,
            Self::FeeValidationFailed => 25,
            Self::LiquidityError => 26,
            Self::StorageError => 27,
            Self::Unauthorized => 28,
            Self::Unknown => 255,
        }
    }
}
