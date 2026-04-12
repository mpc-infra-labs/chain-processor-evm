//! RabbitMQ connection and publish abstraction for the chain-processor.

use lapin::{
    BasicProperties, Channel, Connection, ConnectionProperties,
    options::{BasicPublishOptions, QueueDeclareOptions},
    types::FieldTable,
};
use serde::Serialize;
use std::sync::Arc;
use tracing::info;

#[derive(Clone)]
pub struct RabbitMQPublisher {
    channel: Arc<Channel>,
    queue: String,
}

impl RabbitMQPublisher {
    pub async fn connect() -> Result<Self, lapin::Error> {
        let config = crate::constants::Constants::global();
        let url = &config.rabbitmq_url;

        let conn = Connection::connect(url, ConnectionProperties::default()).await?;
        info!("RabbitMQ connected");

        let channel = conn.create_channel().await?;
        let queue = &config.rabbitmq_tx_status_queue;

        channel
            .queue_declare(
                queue.clone().into(),
                QueueDeclareOptions::default(),
                FieldTable::default(),
            )
            .await?;
        info!(queue = %queue, "RabbitMQ queue declared");

        Ok(Self {
            channel: Arc::new(channel),
            queue: queue.clone(),
        })
    }

    pub async fn publish(&self, payload: &[u8]) -> Result<(), lapin::Error> {
        let confirm = self
            .channel
            .basic_publish(
                "".into(),
                self.queue.clone().into(),
                BasicPublishOptions::default(),
                payload,
                BasicProperties::default(),
            )
            .await?
            .await?;
        let _ = confirm;
        Ok(())
    }

    /// Serialize value to JSON and publish.
    pub async fn publish_json<T: Serialize>(&self, value: &T) -> Result<(), PublishError> {
        let payload =
            serde_json::to_vec(value).map_err(|e| PublishError::Serialize(e.to_string()))?;
        self.publish(&payload).await.map_err(PublishError::Lapin)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PublishError {
    #[error("Serialize: {0}")]
    Serialize(String),
    #[error("Lapin: {0}")]
    Lapin(#[from] lapin::Error),
}
