use crate::models::transaction;
use crate::types::error::AppError;
use crate::types::transaction_status::TransactionStatus;

use sea_orm::{DatabaseConnection, EntityTrait};

#[derive(Debug)]
pub enum StateCheckResult {
    Proceed(transaction::Model),
    RetryBroadcast(transaction::Model),
    AlreadyBroadcasted(transaction::Model),
}

pub async fn check_tx_state(
    db: &DatabaseConnection,
    tx_id: uuid::Uuid,
) -> Result<StateCheckResult, AppError> {
    let record_opt = transaction::Entity::find_by_id(tx_id)
        .one(db)
        .await
        .map_err(AppError::Database)?;

    let record = match record_opt {
        Some(r) => r,
        None => {
            return Err(AppError::Validation(
                "Transaction record not found. Must assemble first.".to_string(),
            ));
        }
    };

    match TransactionStatus::from_str(&record.status) {
        Some(TransactionStatus::CREATED) => Ok(StateCheckResult::Proceed(record)),
        Some(TransactionStatus::SIGNED) => Ok(StateCheckResult::RetryBroadcast(record)),
        Some(TransactionStatus::BROADCASTED | TransactionStatus::SUCCEEDED) => {
            Ok(StateCheckResult::AlreadyBroadcasted(record))
        }
        Some(
            TransactionStatus::OFF_CHAIN_FAILED
            | TransactionStatus::MEMPOOL_FAILED
            | TransactionStatus::ON_CHAIN_FAILED,
        ) => Err(AppError::Conflict(
            "Transaction is in terminal failed state and cannot be broadcasted.".to_string(),
        )),
        None => Err(AppError::Conflict(format!(
            "Unknown or unhandled transaction status: {}",
            record.status
        ))),
    }
}
