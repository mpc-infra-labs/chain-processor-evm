use crate::proto::{
    AssembleEvmTxRequest, ContractCallAction, Erc20ApproveAction, Erc20TransferAction,
    NativeTransferAction, TxType, assemble_evm_tx_request,
};
use crate::types::error::AppError;
use crate::types::tx_type::DbTxType;

use alloy::primitives::{Address, U256};

pub enum ValidatedAction {
    NativeTransfer {
        recipient_address: Address,
        value: U256,
    },
    Erc20Transfer {
        token_address: Address,
        recipient_address: Address,
        token_amount: U256,
        token_decimals: Option<u32>,
    },
    Erc20Approve {
        token_address: Address,
        spender_address: Address,
        token_amount: U256,
        token_decimals: Option<u32>,
    },
    ContractCall {
        recipient_address: Address,
        value: U256,
        data: String,
    },
}

pub struct ValidatedEvmParams {
    pub order_no: String,
    pub chain_id: u64,
    pub from_address: Address,
    pub tx_type: DbTxType,
    pub max_fee_per_gas: Option<u128>,
    pub max_priority_fee_per_gas: Option<u128>,
    pub action: ValidatedAction,
}

pub fn validate_request(req: &AssembleEvmTxRequest) -> Result<ValidatedEvmParams, AppError> {
    if req.order_no.trim().is_empty() {
        return Err(AppError::Validation("order_no cannot be empty".to_string()));
    }
    if req.chain_id == 0 {
        return Err(AppError::Validation("chain_id must be non-zero".to_string()));
    }
    let from_address = parse_eth_address(&req.from_address, "from_address")?;
    let tx_type = TxType::try_from(req.r#type)
        .map_err(|_| AppError::Validation("invalid type".to_string()))?;

    let action = req
        .action
        .as_ref()
        .ok_or_else(|| AppError::Validation("action is required".to_string()))?;

    let (tx_type_db, validated_action) = match (tx_type, action) {
        (
            TxType::NativeTransfer,
            assemble_evm_tx_request::Action::NativeTransfer(NativeTransferAction {
                to_address,
                amount_wei,
            }),
        ) => {
            let recipient_address = parse_eth_address(to_address, "native_transfer.to_address")?;
            let value = parse_u256(amount_wei, "native_transfer.amount_wei")?;
            (
                DbTxType::NativeTransfer,
                ValidatedAction::NativeTransfer {
                    recipient_address,
                    value,
                },
            )
        }
        (
            TxType::Erc20Transfer,
            assemble_evm_tx_request::Action::Erc20Transfer(Erc20TransferAction {
                token_address,
                to_address,
                amount,
                token_decimals,
            }),
        ) => {
            let token_address = parse_eth_address(token_address, "erc20_transfer.token_address")?;
            let recipient_address = parse_eth_address(to_address, "erc20_transfer.to_address")?;
            let token_amount = parse_u256(amount, "erc20_transfer.amount")?;
            (
                DbTxType::Erc20Transfer,
                ValidatedAction::Erc20Transfer {
                    token_address,
                    recipient_address,
                    token_amount,
                    token_decimals: *token_decimals,
                },
            )
        }
        (
            TxType::Erc20Approve,
            assemble_evm_tx_request::Action::Erc20Approve(Erc20ApproveAction {
                token_address,
                spender_address,
                amount,
                token_decimals,
            }),
        ) => {
            let token_address = parse_eth_address(token_address, "erc20_approve.token_address")?;
            let spender_address = parse_eth_address(spender_address, "erc20_approve.spender_address")?;
            let token_amount = parse_u256(amount, "erc20_approve.amount")?;
            (
                DbTxType::Erc20Approve,
                ValidatedAction::Erc20Approve {
                    token_address,
                    spender_address,
                    token_amount,
                    token_decimals: *token_decimals,
                },
            )
        }
        (
            TxType::ContractCall,
            assemble_evm_tx_request::Action::ContractCall(ContractCallAction {
                to_address,
                data,
                value_wei,
            }),
        ) => {
            let recipient_address = parse_eth_address(to_address, "contract_call.to_address")?;
            let value = if value_wei.trim().is_empty() {
                U256::ZERO
            } else {
                parse_u256(value_wei, "contract_call.value_wei")?
            };
            if !data.starts_with("0x") {
                return Err(AppError::Validation("contract_call.data must start with 0x".to_string()));
            }
            (
                DbTxType::ContractCall,
                ValidatedAction::ContractCall {
                    recipient_address,
                    value,
                    data: data.clone(),
                },
            )
        }
        _ => {
            return Err(AppError::Validation(
                "type and action oneof do not match".to_string(),
            ));
        }
    };

    let max_fee_per_gas = req
        .max_fee_per_gas
        .as_deref()
        .map(|s| s.parse::<u128>().map_err(|e| AppError::Validation(format!("Invalid max_fee_per_gas: {}", e))))
        .transpose()?;
    let max_priority_fee_per_gas = req
        .max_priority_fee_per_gas
        .as_deref()
        .map(|s| s.parse::<u128>().map_err(|e| AppError::Validation(format!("Invalid max_priority_fee_per_gas: {}", e))))
        .transpose()?;

    Ok(ValidatedEvmParams {
        order_no: req.order_no.clone(),
        chain_id: req.chain_id,
        from_address,
        tx_type: tx_type_db,
        max_fee_per_gas,
        max_priority_fee_per_gas,
        action: validated_action,
    })
}

fn parse_eth_address(addr: &str, field: &str) -> Result<Address, AppError> {
    let addr = addr.trim();
    if addr.len() != 42 || !addr.starts_with("0x") {
        return Err(AppError::Validation(format!(
            "{} must be a valid Ethereum address (0x + 40 hex chars)",
            field
        )));
    }
    addr.parse::<Address>()
        .map_err(|e| AppError::Validation(format!("{} is invalid: {}", field, e)))
}

fn parse_u256(raw: &str, field: &str) -> Result<U256, AppError> {
    let s = raw.trim();
    let val = if s.starts_with("0x") {
        U256::from_str_radix(s.trim_start_matches("0x"), 16)
    } else {
        s.parse::<U256>()
    }
    .map_err(|e| AppError::Validation(format!("Invalid {}: {}", field, e)))?;

    if val.is_zero() {
        return Err(AppError::Validation(format!("{} must be non-zero", field)));
    }
    Ok(val)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::{AssembleEvmTxRequest, Erc20TransferAction, NativeTransferAction, TxType};

    fn base_request(tx_type: TxType) -> AssembleEvmTxRequest {
        AssembleEvmTxRequest {
            order_no: "order-1".to_string(),
            chain_id: 1,
            from_address: "0x1111111111111111111111111111111111111111".to_string(),
            r#type: tx_type as i32,
            action: None,
            max_fee_per_gas: Some("1000000000".to_string()),
            max_priority_fee_per_gas: Some("100000000".to_string()),
        }
    }

    #[test]
    fn validate_native_transfer_success() {
        let mut req = base_request(TxType::NativeTransfer);
        req.action = Some(assemble_evm_tx_request::Action::NativeTransfer(
            NativeTransferAction {
                to_address: "0x2222222222222222222222222222222222222222".to_string(),
                amount_wei: "12345".to_string(),
            },
        ));

        let validated = validate_request(&req).expect("native transfer should validate");
        assert!(matches!(validated.tx_type, DbTxType::NativeTransfer));
        match validated.action {
            ValidatedAction::NativeTransfer {
                recipient_address,
                value,
            } => {
                assert_eq!(
                    format!("{:?}", recipient_address),
                    "0x2222222222222222222222222222222222222222"
                );
                assert_eq!(value, U256::from(12_345u64));
            }
            _ => panic!("unexpected action"),
        }
    }

    #[test]
    fn validate_type_action_mismatch_fails() {
        let mut req = base_request(TxType::NativeTransfer);
        req.action = Some(assemble_evm_tx_request::Action::Erc20Transfer(
            Erc20TransferAction {
                token_address: "0x3333333333333333333333333333333333333333".to_string(),
                to_address: "0x4444444444444444444444444444444444444444".to_string(),
                amount: "10".to_string(),
                token_decimals: Some(6),
            },
        ));

        let result = validate_request(&req);
        assert!(result.is_err(), "type/action mismatch must fail");
        let err_text = match result {
            Ok(_) => String::new(),
            Err(err) => err.to_string(),
        };
        assert!(
            err_text.contains("type and action oneof do not match"),
            "unexpected error: {}",
            err_text
        );
    }
}
