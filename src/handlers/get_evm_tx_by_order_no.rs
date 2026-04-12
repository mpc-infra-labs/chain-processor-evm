use crate::models::transaction;
use crate::types::error::AppError;
use tonic::{Request, Response, Status};

use sea_orm::DatabaseConnection;

use crate::proto::{GetEvmTxByOrderNoRequest, GetEvmTxResponse};

pub async fn handle(
    db: &DatabaseConnection,
    request: Request<GetEvmTxByOrderNoRequest>,
) -> Result<Response<GetEvmTxResponse>, Status> {
    let inner = request.into_inner();
    let order_no = inner.order_no.trim();
    if order_no.is_empty() {
        return Err(Status::invalid_argument("order_no is required"));
    }

    let model = transaction::Entity::get_by_order_no(db, order_no)
        .await
        .map_err(|e| {
            let app_err: AppError = e.into();
            Status::internal(app_err.to_string())
        })?;
    let model = model.ok_or_else(|| Status::not_found("transaction not found"))?;
    Ok(Response::new(model.format_for_get()))
}
