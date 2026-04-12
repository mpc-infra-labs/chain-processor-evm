use sea_orm::DbErr;
use thiserror::Error;
use tonic::Status;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Validation Error: {0}")]
    Validation(String),

    #[error("Database Error: {0}")]
    Database(#[from] DbErr),

    #[error("Conflict Error: {0}")]
    Conflict(String),

    #[error("RPC Error: {0}")]
    Rpc(String),

    #[error("Configuration Error: {0}")]
    Config(String),

    #[error("Internal Error: {0}")]
    Internal(String),
}

impl From<AppError> for Status {
    fn from(err: AppError) -> Self {
        match err {
            AppError::Validation(msg) => Status::invalid_argument(msg),
            AppError::Database(e) => Status::internal(format!("Database error: {}", e)),
            AppError::Conflict(msg) => Status::failed_precondition(msg),
            AppError::Rpc(msg) => Status::internal(format!("RPC error: {}", msg)),
            AppError::Config(msg) => Status::internal(format!("Config error: {}", msg)),
            AppError::Internal(msg) => Status::internal(msg),
        }
    }
}
