use crate::models::transaction;
use crate::types::error::AppError;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use tonic::{Request, Response, Status};

use crate::proto::{GetEvmTxRequest, GetEvmTxResponse};

pub async fn handle(
    db: &DatabaseConnection,
    request: Request<GetEvmTxRequest>,
) -> Result<Response<GetEvmTxResponse>, Status> {
    let inner = request.into_inner();
    let tx_id = inner.tx_id.trim();
    if tx_id.is_empty() {
        return Err(Status::invalid_argument("tx_id is required"));
    }

    let uuid =
        uuid::Uuid::parse_str(tx_id).map_err(|_| Status::invalid_argument("invalid tx_id"))?;

    let model = transaction::Entity::find()
        .filter(transaction::Column::Id.eq(uuid))
        .one(db)
        .await
        .map_err(|e| {
            let app_err: AppError = e.into();
            Status::internal(app_err.to_string())
        })?;

    let model = model.ok_or_else(|| Status::not_found("transaction not found"))?;
    Ok(Response::new(model.format_for_get()))
}
