pub mod assembler;
pub mod idempotency;
pub mod validate;

use sea_orm::DatabaseConnection;
use tonic::{Request, Response, Status};

use crate::models::transaction::{self, CreateAssembleRecordParams};
use crate::proto::{AssembleEvmTxRequest, AssembleEvmTxResponse};
use crate::services::eth_provider::EthProvider;
use crate::types::error::AppError;
use crate::types::service::Service;
use crate::types::transaction_status::TransactionStatus;

use self::assembler::assemble_tx_and_hash;
use self::idempotency::{check_idempotency, check_no_pending_tx_for_address};
use self::validate::validate_request;

pub async fn handle(
    db: &DatabaseConnection,
    eth: &EthProvider,
    request: Request<AssembleEvmTxRequest>,
) -> Result<Response<AssembleEvmTxResponse>, Status> {
    let req = request.into_inner();
    let params = validate_request(&req)?;

    if let Some(existing) = check_idempotency(db, &params.order_no).await? {
        return Ok(Response::new(existing.format()));
    }

    check_no_pending_tx_for_address(db, &req.from_address).await?;
    let nonce = eth.get_nonce(&req.from_address).await?;

    let (max_fee, priority_fee) = match (params.max_fee_per_gas, params.max_priority_fee_per_gas) {
        (Some(f), Some(p)) => (f, p),
        _ => {
            let (f_str, p_str) = eth.get_gas_fee().await?;
            let f = f_str
                .parse::<u128>()
                .map_err(|e| AppError::Rpc(format!("Invalid max_fee_per_gas from node: {}", e)))?;
            let p = p_str.parse::<u128>().map_err(|e| {
                AppError::Rpc(format!("Invalid max_priority_fee_per_gas from node: {}", e))
            })?;
            (f, p)
        }
    };

    let assembled = assemble_tx_and_hash(&params, nonce, max_fee, priority_fee)?;
    let model = transaction::Entity::create_assemble_record(
        db,
        CreateAssembleRecordParams {
            order_no: params.order_no.clone(),
            chain_id: params.chain_id,
            from_address: format!("{:?}", params.from_address),
            recipient_address: assembled.recipient_address,
            value: assembled.value,
            r#type: params.tx_type.as_str().to_string(),
            spender_address: assembled.spender_address,
            token_address: assembled.token_address,
            token_amount: assembled.token_amount,
            token_decimals: assembled.token_decimals,
            data: assembled.data,
            meta: None,
            gas_limit: assembled.gas_limit as i64,
            max_fee_per_gas: max_fee.to_string(),
            max_priority_fee_per_gas: priority_fee.to_string(),
            nonce: nonce as i64,
            payload_hash: assembled.payload_hash.clone(),
            payload: assembled.payload.clone(),
            status: TransactionStatus::CREATED.to_string(),
            service: Service::COORDINATOR.to_string(),
        },
    )
    .await
    .map_err(AppError::Database)?;

    Ok(Response::new(model.format()))
}
