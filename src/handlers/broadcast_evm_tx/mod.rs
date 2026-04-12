pub mod builder;
pub mod recover;
pub mod state_check;
pub mod validate;

use sea_orm::DatabaseConnection;
use tonic::{Request, Response, Status};
use tracing::{error, info};

use crate::models::transaction;
use crate::proto::{BroadcastEvmTxRequest, BroadcastEvmTxResponse};
use crate::services::eth_provider::EthProvider;
use crate::types::transaction_status::TransactionStatus;

use self::builder::build_signed_tx;
use self::recover::recover_and_verify;
use self::state_check::{StateCheckResult, check_tx_state};
use self::validate::validate_request;

pub async fn handle(
    db: &DatabaseConnection,
    eth: &EthProvider,
    request: Request<BroadcastEvmTxRequest>,
) -> Result<Response<BroadcastEvmTxResponse>, Status> {
    let req = request.into_inner();
    let params = validate_request(&req)?;

    let state_res = check_tx_state(db, params.tx_id).await?;
    let (_tx_hash, raw_bytes, signed_record) = match state_res {
        StateCheckResult::AlreadyBroadcasted(record) => {
            return Ok(Response::new(BroadcastEvmTxResponse {
                tx_id: record.id.to_string(),
                tx_hash: record.tx_hash.unwrap_or_default(),
                status: record.status,
                r: record.signature_r.unwrap_or_default(),
                s: record.signature_s.unwrap_or_default(),
                v: record.signature_v.unwrap_or_default() as u32,
            }));
        }
        StateCheckResult::RetryBroadcast(record) => {
            let (tx_hash, raw_bytes) = builder::build_signed_tx_from_record(&record)?;
            (tx_hash, raw_bytes, record)
        }
        StateCheckResult::Proceed(record) => {
            let expected_from = record.from_address.as_deref().unwrap_or_default();
            let payload_hash = record.payload_hash.as_deref().unwrap_or_default();
            let signature = recover_and_verify(params.r, params.s, req.v, payload_hash, expected_from)?;
            let (tx_hash, raw_bytes) = build_signed_tx(&record, signature)?;
            let signed_record = transaction::Entity::update_status(
                db,
                record,
                TransactionStatus::SIGNED,
                Some(req.r.clone()),
                Some(req.s.clone()),
                Some(req.v as i64),
                Some(tx_hash.clone()),
                None,
            )
            .await
            .map_err(|e| Status::internal(format!("Database error: {}", e)))?;
            (tx_hash, raw_bytes, signed_record)
        }
    };

    let broadcast_result = eth.send_raw_transaction(&raw_bytes).await;
    let (new_status, failure_reason) = TransactionStatus::from_broadcast_result(broadcast_result)?;
    if new_status == TransactionStatus::OFF_CHAIN_FAILED {
        info!(
            "Broadcast failed for tx {} (order_no={}): {}",
            signed_record.id,
            signed_record.order_no,
            failure_reason.as_deref().unwrap_or("unknown")
        );
        error!(
            "OFF_CHAIN_FAILED: order_no={}, reason={}",
            signed_record.order_no,
            failure_reason.as_deref().unwrap_or("unknown")
        );
    }

    let updated_record = transaction::Entity::update_status(
        db,
        signed_record,
        new_status,
        None,
        None,
        None,
        None,
        failure_reason,
    )
    .await
    .map_err(|e| Status::internal(format!("Database error: {}", e)))?;

    Ok(Response::new(BroadcastEvmTxResponse {
        tx_id: updated_record.id.to_string(),
        tx_hash: updated_record.tx_hash.unwrap_or_default(),
        status: updated_record.status,
        r: updated_record.signature_r.unwrap_or_default(),
        s: updated_record.signature_s.unwrap_or_default(),
        v: updated_record.signature_v.unwrap_or_default() as u32,
    }))
}
