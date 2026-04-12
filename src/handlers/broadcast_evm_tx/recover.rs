use crate::types::error::AppError;

use alloy::primitives::{B256, U256};
use alloy::signers::Signature;

pub fn recover_and_verify(
    r: U256,
    s: U256,
    v: u32,
    payload_hash_hex: &str,
    expected_from_address: &str,
) -> Result<Signature, AppError> {
    let hash_bytes = payload_hash_hex.trim_start_matches("0x");
    let payload_hash: B256 = hash_bytes
        .parse()
        .map_err(|e| AppError::Internal(format!("Invalid stored payload hash: {}", e)))?;

    let y_parity = match v {
        0 | 1 => v == 1,
        27 | 28 => v == 28,
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported signature v value: {}",
                v
            )));
        }
    };

    let signature = Signature::from_scalars_and_parity(r.into(), s.into(), y_parity);
    let recovered_address = signature
        .recover_address_from_prehash(&payload_hash)
        .map_err(|e| AppError::Validation(format!("Failed to recover address from signature: {}", e)))?;

    let expected_addr = expected_from_address.trim_start_matches("0x").to_lowercase();
    let recovered_addr = format!("{:?}", recovered_address).trim_start_matches("0x").to_lowercase();
    if expected_addr != recovered_addr {
        return Err(AppError::Validation(format!(
            "Signature recovery mismatch. Expected: 0x{}, Recovered: 0x{}",
            expected_addr, recovered_addr
        )));
    }
    Ok(signature)
}
