use crate::proto::BroadcastEvmTxRequest;
use crate::types::error::AppError;

use alloy::primitives::U256;
use uuid::Uuid;

pub struct ValidatedBroadcastParams {
    pub tx_id: Uuid,
    pub r: U256,
    pub s: U256,
}

pub fn validate_request(req: &BroadcastEvmTxRequest) -> Result<ValidatedBroadcastParams, AppError> {
    let tx_id = Uuid::parse_str(&req.tx_id)
        .map_err(|e| AppError::Validation(format!("Invalid tx_id format: {}", e)))?;
    let r = parse_u256(&req.r, "r")?;
    let s = parse_u256(&req.s, "s")?;
    Ok(ValidatedBroadcastParams { tx_id, r, s })
}

fn parse_u256(raw: &str, field: &str) -> Result<U256, AppError> {
    let s = raw.trim();
    let val = if s.starts_with("0x") {
        U256::from_str_radix(s.trim_start_matches("0x"), 16)
    } else {
        s.parse::<U256>()
    }
    .map_err(|e| AppError::Validation(format!("Invalid signature '{}': {}", field, e)))?;
    Ok(val)
}
