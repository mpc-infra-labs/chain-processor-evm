use alloy::consensus::TxEip1559;
use alloy::primitives::{TxKind, U256};
use alloy::rlp::Encodable;

use crate::types::error::AppError;

use super::validate::{ValidatedAction, ValidatedEvmParams};

pub struct AssembledTx {
    pub payload: String,
    pub payload_hash: String,
    pub recipient_address: String,
    pub value: String,
    pub data: Option<String>,
    pub spender_address: Option<String>,
    pub token_address: Option<String>,
    pub token_amount: Option<String>,
    pub token_decimals: Option<i32>,
    pub gas_limit: u64,
}

pub fn assemble_tx_and_hash(
    params: &ValidatedEvmParams,
    nonce: u64,
    max_fee_per_gas: u128,
    max_priority_fee_per_gas: u128,
) -> Result<AssembledTx, AppError> {
    let (to, value, input, gas_limit, assembled) = match &params.action {
        ValidatedAction::NativeTransfer {
            recipient_address,
            value,
        } => (
            TxKind::Call(*recipient_address),
            *value,
            Default::default(),
            21_000,
            AssembledTx {
                payload: String::new(),
                payload_hash: String::new(),
                recipient_address: format!("{:?}", recipient_address),
                value: value.to_string(),
                data: None,
                spender_address: None,
                token_address: None,
                token_amount: None,
                token_decimals: None,
                gas_limit: 21_000,
            },
        ),
        ValidatedAction::Erc20Transfer {
            token_address,
            recipient_address,
            token_amount,
            token_decimals,
        } => {
            let calldata = build_erc20_transfer_calldata(*recipient_address, *token_amount);
            (
                TxKind::Call(*token_address),
                U256::ZERO,
                calldata.clone().into(),
                65_000,
                AssembledTx {
                    payload: String::new(),
                    payload_hash: String::new(),
                    recipient_address: format!("{:?}", recipient_address),
                    value: "0".to_string(),
                    data: Some(format!("0x{}", alloy::hex::encode(calldata))),
                    spender_address: None,
                    token_address: Some(format!("{:?}", token_address)),
                    token_amount: Some(token_amount.to_string()),
                    token_decimals: token_decimals.map(|v| v as i32),
                    gas_limit: 65_000,
                },
            )
        }
        ValidatedAction::Erc20Approve {
            token_address,
            spender_address,
            token_amount,
            token_decimals,
        } => {
            let calldata = build_erc20_approve_calldata(*spender_address, *token_amount);
            (
                TxKind::Call(*token_address),
                U256::ZERO,
                calldata.clone().into(),
                65_000,
                AssembledTx {
                    payload: String::new(),
                    payload_hash: String::new(),
                    recipient_address: String::new(),
                    value: "0".to_string(),
                    data: Some(format!("0x{}", alloy::hex::encode(calldata))),
                    spender_address: Some(format!("{:?}", spender_address)),
                    token_address: Some(format!("{:?}", token_address)),
                    token_amount: Some(token_amount.to_string()),
                    token_decimals: token_decimals.map(|v| v as i32),
                    gas_limit: 65_000,
                },
            )
        }
        ValidatedAction::ContractCall {
            recipient_address,
            value,
            data,
        } => {
            let raw_data = alloy::hex::decode(data.trim_start_matches("0x"))
                .map_err(|e| AppError::Validation(format!("invalid contract_call.data: {}", e)))?;
            (
                TxKind::Call(*recipient_address),
                *value,
                raw_data.into(),
                80_000,
                AssembledTx {
                    payload: String::new(),
                    payload_hash: String::new(),
                    recipient_address: format!("{:?}", recipient_address),
                    value: value.to_string(),
                    data: Some(data.clone()),
                    spender_address: None,
                    token_address: None,
                    token_amount: None,
                    token_decimals: None,
                    gas_limit: 80_000,
                },
            )
        }
    };

    let tx = TxEip1559 {
        chain_id: params.chain_id,
        nonce,
        gas_limit,
        max_fee_per_gas,
        max_priority_fee_per_gas,
        to,
        value,
        access_list: Default::default(),
        input,
    };

    let mut payload_buf = vec![0x02u8];
    tx.encode(&mut payload_buf);
    let payload = format!("0x{}", alloy::hex::encode(&payload_buf));
    let payload_hash = format!("0x{}", alloy::hex::encode(alloy::primitives::keccak256(&payload_buf)));

    Ok(AssembledTx {
        payload,
        payload_hash,
        ..assembled
    })
}

fn build_erc20_transfer_calldata(to: alloy::primitives::Address, amount: U256) -> Vec<u8> {
    let mut data = Vec::with_capacity(4 + 32 + 32);
    data.extend_from_slice(&[0xa9, 0x05, 0x9c, 0xbb]);
    let mut to_slot = [0u8; 32];
    to_slot[12..].copy_from_slice(to.as_slice());
    data.extend_from_slice(&to_slot);
    data.extend_from_slice(&amount.to_be_bytes::<32>());
    data
}

fn build_erc20_approve_calldata(spender: alloy::primitives::Address, amount: U256) -> Vec<u8> {
    let mut data = Vec::with_capacity(4 + 32 + 32);
    data.extend_from_slice(&[0x09, 0x5e, 0xa7, 0xb3]);
    let mut spender_slot = [0u8; 32];
    spender_slot[12..].copy_from_slice(spender.as_slice());
    data.extend_from_slice(&spender_slot);
    data.extend_from_slice(&amount.to_be_bytes::<32>());
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handlers::assemble_evm_tx::validate::{ValidatedAction, ValidatedEvmParams};
    use crate::types::tx_type::DbTxType;
    use alloy::primitives::Address;

    fn base_params(action: ValidatedAction, tx_type: DbTxType) -> ValidatedEvmParams {
        ValidatedEvmParams {
            order_no: "order-assembler".to_string(),
            chain_id: 1,
            from_address: "0x1111111111111111111111111111111111111111"
                .parse::<Address>()
                .expect("valid address"),
            tx_type,
            max_fee_per_gas: Some(1_000_000_000),
            max_priority_fee_per_gas: Some(100_000_000),
            action,
        }
    }

    #[test]
    fn assemble_native_transfer_sets_expected_fields() {
        let params = base_params(
            ValidatedAction::NativeTransfer {
                recipient_address: "0x2222222222222222222222222222222222222222"
                    .parse()
                    .expect("valid address"),
                value: U256::from(100u64),
            },
            DbTxType::NativeTransfer,
        );

        let assembled = assemble_tx_and_hash(&params, 7, 1_000_000_000, 100_000_000)
            .expect("assemble native transfer");

        assert!(assembled.payload.starts_with("0x02"));
        assert!(assembled.payload_hash.starts_with("0x"));
        assert_eq!(assembled.recipient_address, "0x2222222222222222222222222222222222222222");
        assert_eq!(assembled.value, "100");
        assert_eq!(assembled.gas_limit, 21_000);
        assert!(assembled.data.is_none());
    }

    #[test]
    fn assemble_erc20_transfer_uses_token_contract_and_calldata() {
        let params = base_params(
            ValidatedAction::Erc20Transfer {
                token_address: "0x3333333333333333333333333333333333333333"
                    .parse()
                    .expect("valid address"),
                recipient_address: "0x4444444444444444444444444444444444444444"
                    .parse()
                    .expect("valid address"),
                token_amount: U256::from(42u64),
                token_decimals: Some(6),
            },
            DbTxType::Erc20Transfer,
        );

        let assembled = assemble_tx_and_hash(&params, 8, 1_000_000_000, 100_000_000)
            .expect("assemble erc20 transfer");

        assert_eq!(assembled.value, "0");
        assert_eq!(assembled.gas_limit, 65_000);
        assert_eq!(
            assembled.token_address.as_deref(),
            Some("0x3333333333333333333333333333333333333333")
        );
        assert_eq!(assembled.token_amount.as_deref(), Some("42"));
        assert!(
            assembled
                .data
                .as_deref()
                .is_some_and(|v| v.starts_with("0xa9059cbb")),
            "erc20 transfer calldata should use transfer selector"
        );
    }
}
