use async_trait::async_trait;
use serde::Serialize;
use std::sync::Arc;
use tracing::info;

use crate::models::transaction::Model as TransactionModel;
use crate::services::rabbitmq::RabbitMQPublisher;

#[derive(Debug, Serialize)]
pub struct TxStatusNotification {
    pub tx_id: String,
    pub order_no: String,
    pub tx_hash: Option<String>,
    pub status: String,
    pub chain_id: String,
    pub error_message: Option<String>,
}

impl From<&TransactionModel> for TxStatusNotification {
    fn from(tx: &TransactionModel) -> Self {
        Self {
            tx_id: tx.id.to_string(),
            order_no: tx.order_no.clone(),
            tx_hash: tx.tx_hash.clone(),
            status: tx.status.clone(),
            chain_id: tx.chain_id.clone(),
            error_message: tx.revert_reason.clone(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum NotificationError {
    #[error("Message bus error: {0}")]
    BusError(String),
}

/// Trait to define the dependency for sending transaction status to the Message Bus.
#[async_trait]
pub trait Notifier: Send + Sync {
    async fn notify_transaction_status(
        &self,
        tx: &TransactionModel,
    ) -> Result<(), NotificationError>;
}

/// A placeholder implementation of the Notifier that just logs to stdout.
#[allow(dead_code)]
pub struct PlaceholderNotifier;

#[async_trait]
impl Notifier for PlaceholderNotifier {
    async fn notify_transaction_status(
        &self,
        tx: &TransactionModel,
    ) -> Result<(), NotificationError> {
        let msg = TxStatusNotification::from(tx);
        info!(
            "PlaceholderNotifier: Successfully published message to Message Bus: {:?}",
            msg
        );
        Ok(())
    }
}

/// RabbitMQ implementation of Notifier: publishes TxStatusNotification as JSON to the message bus.
pub struct RabbitMQNotifier {
    publisher: Arc<RabbitMQPublisher>,
}

impl RabbitMQNotifier {
    pub fn new(publisher: Arc<RabbitMQPublisher>) -> Self {
        Self { publisher }
    }
}

#[async_trait]
impl Notifier for RabbitMQNotifier {
    async fn notify_transaction_status(
        &self,
        tx: &TransactionModel,
    ) -> Result<(), NotificationError> {
        println!("[dev-debug] RabbitMQNotifier: notify_transaction_status for id={:?}", tx.id);
        let msg = TxStatusNotification::from(tx);
        self.publisher
            .publish_json(&msg)
            .await
            .map_err(|e| NotificationError::BusError(e.to_string()))?;
        info!("RabbitMQNotifier: published tx status for tx_id={}", tx.id);
        Ok(())
    }
}

