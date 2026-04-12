use crate::models::transaction;
use crate::types::error::AppError;
use crate::types::tx_type::DbTxType;

use alloy::consensus::{SignableTransaction, TxEip1559, TxEnvelope};
use alloy::eips::eip2718::Encodable2718;
use alloy::primitives::{Address, TxKind, U256};
use alloy::signers::Signature;
use std::str::FromStr;

pub fn build_signed_tx_from_record(
    record: &transaction::Model,
) -> Result<(String, Vec<u8>), AppError> {
    let r_hex = record
        .signature_r
        .as_deref()
        .ok_or_else(|| AppError::Internal("Missing signature_r in db".to_string()))?;
    let s_hex = record
        .signature_s
        .as_deref()
        .ok_or_else(|| AppError::Internal("Missing signature_s in db".to_string()))?;
    let v_val = record
        .signature_v
        .ok_or_else(|| AppError::Internal("Missing signature_v in db".to_string()))?;

    let r = U256::from_str(r_hex.trim_start_matches("0x"))
        .map_err(|e| AppError::Internal(format!("Invalid signature_r in db: {}", e)))?;
    let s = U256::from_str(s_hex.trim_start_matches("0x"))
        .map_err(|e| AppError::Internal(format!("Invalid signature_s in db: {}", e)))?;
    let y_parity = match v_val {
        0 | 1 => v_val == 1,
        27 | 28 => v_val == 28,
        _ => return Err(AppError::Internal(format!("Unsupported signature v in db: {}", v_val))),
    };
    let signature = Signature::from_scalars_and_parity(r.into(), s.into(), y_parity);
    build_signed_tx(record, signature)
}

pub fn build_signed_tx(
    record: &transaction::Model,
    signature: Signature,
) -> Result<(String, Vec<u8>), AppError> {
    let chain_id = record.chain_id.parse::<u64>().unwrap_or_default();
    let nonce = record.nonce.unwrap_or(0) as u64;
    let tx_type = DbTxType::from_db(&record.r#type);
    let to_addr_raw = match tx_type {
        DbTxType::NativeTransfer | DbTxType::ContractCall => record.recipient_address.as_str(),
        DbTxType::Erc20Transfer | DbTxType::Erc20Approve => record
            .token_address
            .as_deref()
            .ok_or_else(|| AppError::Internal("Missing token_address in db".to_string()))?,
    };
    let to_addr = Address::from_str(to_addr_raw)
        .map_err(|e| AppError::Internal(format!("Invalid to address in db: {}", e)))?;
    let value = if record.value.starts_with("0x") {
        U256::from_str_radix(record.value.trim_start_matches("0x"), 16)
    } else {
        record.value.parse::<U256>()
    }
    .unwrap_or_default();
    let input_bytes = match tx_type {
        DbTxType::NativeTransfer => Vec::new(),
        DbTxType::Erc20Transfer | DbTxType::Erc20Approve | DbTxType::ContractCall => {
            let v = record
                .data
                .as_deref()
                .ok_or_else(|| AppError::Internal("Missing data in db".to_string()))?;
            alloy::hex::decode(v.trim_start_matches("0x"))
                .map_err(|e| AppError::Internal(format!("Invalid data in db: {}", e)))?
        }
    };

    let max_fee = record
        .max_fee_per_gas
        .as_deref()
        .unwrap_or("0")
        .parse::<u128>()
        .unwrap_or_default();
    let priority_fee = record
        .max_priority_fee_per_gas
        .as_deref()
        .unwrap_or("0")
        .parse::<u128>()
        .unwrap_or_default();
    let gas_limit = record
        .gas_limit
        .and_then(|v| u64::try_from(v).ok())
        .unwrap_or(21_000);

    let tx = TxEip1559 {
        chain_id,
        nonce,
        gas_limit,
        max_fee_per_gas: max_fee,
        max_priority_fee_per_gas: priority_fee,
        to: TxKind::Call(to_addr),
        value,
        access_list: Default::default(),
        input: input_bytes.into(),
    };

    let signed_tx = tx.into_signed(signature);
    let derived_tx_hash = *signed_tx.hash();
    let derived_hash_hex = format!("0x{}", alloy::hex::encode(derived_tx_hash));
    let envelope = TxEnvelope::Eip1559(signed_tx);
    let raw_bytes = envelope.encoded_2718();
    Ok((derived_hash_hex, raw_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::transaction;
    use chrono::Utc;
    use uuid::Uuid;

    fn base_record(tx_type: &str) -> transaction::Model {
        transaction::Model {
            id: Uuid::now_v7(),
            generation: 0,
            order_no: "order-builder".to_string(),
            status: "assembled".to_string(),
            chain_id: "1".to_string(),
            from_address: Some("0x1111111111111111111111111111111111111111".to_string()),
            recipient_address: "0x2222222222222222222222222222222222222222".to_string(),
            value: "0".to_string(),
            r#type: tx_type.to_string(),
            spender_address: None,
            token_address: None,
            token_amount: None,
            token_decimals: None,
            data: None,
            meta: None,
            gas_limit: Some(65_000),
            max_fee_per_gas: Some("1000000000".to_string()),
            max_priority_fee_per_gas: Some("100000000".to_string()),
            nonce: Some(1),
            signature_r: None,
            signature_s: None,
            signature_v: None,
            tx_hash: None,
            notify_status: "pending".to_string(),
            revert_reason: None,
            payload_hash: None,
            payload: None,
            create_time: Utc::now().into(),
            update_time: Utc::now().into(),
            service: Some("unit-test".to_string()),
        }
    }

    #[test]
    fn build_signed_tx_erc20_requires_token_address() {
        let record = base_record("erc20_transfer");
        let sig = Signature::from_scalars_and_parity([1u8; 32].into(), [2u8; 32].into(), true);

        let err = build_signed_tx(&record, sig).expect_err("missing token_address should fail");
        assert!(
            err.to_string().contains("Missing token_address in db"),
            "unexpected error: {}",
            err
        );
    }

    #[test]
    fn build_signed_tx_native_accepts_empty_input_data() {
        let mut record = base_record("native_transfer");
        record.value = "100".to_string();
        let sig = Signature::from_scalars_and_parity([1u8; 32].into(), [2u8; 32].into(), false);

        let (hash, raw) = build_signed_tx(&record, sig).expect("native transfer should build");
        assert!(hash.starts_with("0x"));
        assert!(!raw.is_empty());
    }
}
