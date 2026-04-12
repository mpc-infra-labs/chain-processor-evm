use crate::models::transaction;
use crate::types::error::AppError;

use sea_orm::DatabaseConnection;

pub async fn check_idempotency(
    db: &DatabaseConnection,
    order_no: &str,
) -> Result<Option<transaction::Model>, AppError> {
    transaction::Entity::get_by_order_no(db, order_no)
        .await
        .map_err(AppError::Database)
}

pub async fn check_no_pending_tx_for_address(
    db: &DatabaseConnection,
    from_address: &str,
) -> Result<(), AppError> {
    let record = transaction::Entity::find_pending_by_from_address(db, from_address)
        .await
        .map_err(AppError::Database)?;

    if record.is_some() {
        return Err(AppError::Conflict(
            "An active transaction already exists for this address".to_string(),
        ));
    }
    Ok(())
}
