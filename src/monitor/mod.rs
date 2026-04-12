pub mod notifier;
pub mod poller;
pub mod webhook;

use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use std::sync::Arc;
use tracing::{error, info, warn};

use crate::handlers::broadcast_evm_tx::builder;
use crate::models::transaction::ActiveModel;
use crate::models::transaction::Entity as TransactionEntity;
use crate::monitor::notifier::Notifier;
use crate::services::eth_provider::EthProvider;
use crate::types::notification_status::NotificationStatus;
use crate::types::transaction_status::TransactionStatus;

#[derive(Debug, Clone)]
pub struct TxEvent {
    pub tx_hash: String,
    pub status: TxStatusEvent,
    #[allow(dead_code)]
    pub log_index: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TxStatusEvent {
    Mined,
    Dropped,
}

pub struct MonitorCore {
    pub db: DatabaseConnection,
    pub notifier: Arc<dyn Notifier>,
}

impl MonitorCore {
    pub fn new(db: DatabaseConnection, notifier: Arc<dyn Notifier>) -> Self {
        Self { db, notifier }
    }

    pub async fn process_tx_event(
        &self,
        event: TxEvent,
        revert_reason: Option<String>,
    ) -> Result<(), eyre::Error> {
        println!("[dev-debug] Processing tx event: {:?}", event);
        info!("Processing tx event: {:?}", event);

        // TODO: 这里用最简单的做法根据tx_hash查询数据库
        // 如果兼容加速(gas变了，nonce不变，tx_hash变了), 应该 ChainID + From + Nonce
        let tx = TransactionEntity::find()
            .filter(crate::models::transaction::Column::TxHash.eq(&event.tx_hash))
            .one(&self.db)
            .await?;

        let tx = match tx {
            Some(t) => t,
            None => {
                warn!("Transaction with hash {} not found in db", event.tx_hash);
                return Ok(());
            }
        };

        match TransactionStatus::from_str(&tx.status) {
            Some(TransactionStatus::SUCCEEDED | TransactionStatus::ON_CHAIN_FAILED) => {
                info!(
                    "Transaction {} already in terminal status {}",
                    tx.order_no, tx.status
                );
                return Ok(());
            }
            Some(TransactionStatus::CREATED) => {
                eyre::bail!("Transaction {} in invalid status: CREATED", tx.order_no);
            }

            _ => {}
        }

        let new_status = if event.status == TxStatusEvent::Mined && revert_reason.is_none() {
            TransactionStatus::SUCCEEDED
        } else {
            TransactionStatus::ON_CHAIN_FAILED
        };

        let mut active_tx: ActiveModel = tx.clone().into();
        active_tx.status = Set(new_status.to_string());
        active_tx.notify_status = Set(NotificationStatus::PENDING.to_string());
        if let Some(reason) = revert_reason.clone() {
            active_tx.revert_reason = Set(Some(reason));
        }
        active_tx.update_time = Set(chrono::Utc::now().into());

        let updated_tx = active_tx.update(&self.db).await?;
        info!(
            "Updated tx {} to status {}",
            updated_tx.order_no, updated_tx.status
        );

        match self.notifier.notify_transaction_status(&updated_tx).await {
            Ok(_) => {
                let mut success_tx: ActiveModel = updated_tx.into();
                success_tx.notify_status = Set(NotificationStatus::SUCCESS.to_string());
                let _ = success_tx.update(&self.db).await;
                info!("Successfully notified message queue for tx {}", event.tx_hash);
            }
            Err(e) => {
                error!(
                    "Failed to notify message queue for tx {}: {}. Will retry in poller",
                    event.tx_hash, e
                );
            }
        }

        Ok(())
    }

    pub async fn retry_signed_transactions(&self, eth: &EthProvider) -> Result<(), eyre::Error> {
        let signed_txs = TransactionEntity::find()
            .filter(
                crate::models::transaction::Column::Status.eq(TransactionStatus::SIGNED.as_str()),
            )
            .all(&self.db)
            .await?;

        for tx in signed_txs {
            info!("Retry signed tx: {}", tx.order_no);
            let (_tx_hash, raw_bytes) = match builder::build_signed_tx_from_record(&tx) {
                Ok(res) => res,
                Err(e) => {
                    error!("Failed to rebuild signed tx {}: {}", tx.order_no, e);
                    continue;
                }
            };

            let broadcast_result = eth.send_raw_transaction(&raw_bytes).await;
            match TransactionStatus::from_broadcast_result(broadcast_result) {
                Ok((new_status, failure_reason)) => {
                    if new_status == TransactionStatus::OFF_CHAIN_FAILED {
                        info!(
                            "Retry broadcast failed for tx {}: {}",
                            tx.order_no,
                            failure_reason.as_deref().unwrap_or("unknown")
                        );
                        error!(
                            "OFF_CHAIN_FAILED: order_no={}, reason={}",
                            tx.order_no,
                            failure_reason.as_deref().unwrap_or("unknown")
                        );
                    }
                    let _ = TransactionEntity::update_status(
                        &self.db,
                        tx,
                        new_status,
                        None,
                        None,
                        None,
                        None,
                        failure_reason,
                    )
                    .await;
                }
                Err(e) => {
                    error!("Retry broadcast tx {} failed: {:?}", tx.order_no, e);
                }
            }
        }
        Ok(())
    }

    pub async fn poll_broadcasted_and_update(&self, eth: &EthProvider) -> Result<(), eyre::Error> {
        let broadcasted = TransactionEntity::find()
            .filter(
                crate::models::transaction::Column::Status
                    .eq(TransactionStatus::BROADCASTED.as_str()),
            )
            .filter(crate::models::transaction::Column::TxHash.is_not_null())
            .all(&self.db)
            .await?;

        for tx in broadcasted {
            let tx_hash = match &tx.tx_hash {
                Some(h) => h.clone(),
                None => continue,
            };
            let receipt = match eth.get_transaction_receipt(&tx_hash).await {
                Ok(r) => r,
                Err(e) => {
                    warn!("get_transaction_receipt {} failed: {}", tx_hash, e);
                    continue;
                }
            };

            let new_status = match receipt {
                Some(receipt_ok) => {
                    if receipt_ok {
                        TransactionStatus::SUCCEEDED
                    } else {
                        TransactionStatus::ON_CHAIN_FAILED
                    }
                }
                None => {
                    // No receipt: tx may still be pending or dropped from mempool
                    match eth.get_transaction(&tx_hash).await {
                        Ok(Some(_)) => continue, // Still in mempool or chain, wait
                        Ok(None) => {
                            // Tx not found: dropped from mempool, never mined
                            TransactionStatus::MEMPOOL_FAILED
                        }
                        Err(e) => {
                            warn!("get_transaction {} failed: {}", tx_hash, e);
                            continue;
                        }
                    }
                }
            };

            let mut active_tx: ActiveModel = tx.clone().into();
            active_tx.status = Set(new_status.to_string());
            active_tx.notify_status = Set(NotificationStatus::PENDING.to_string());
            active_tx.update_time = Set(chrono::Utc::now().into());

            let updated_tx = active_tx.update(&self.db).await?;
            info!(
                "Poll: updated tx {} to status {} (tx_hash={})",
                updated_tx.order_no, updated_tx.status, tx_hash
            );

            match self.notifier.notify_transaction_status(&updated_tx).await {
                Ok(_) => {
                    let mut success_tx: ActiveModel = updated_tx.into();
                    success_tx.notify_status = Set(NotificationStatus::SUCCESS.to_string());
                    let _ = success_tx.update(&self.db).await;
                    info!("Poll: notified message bus for tx {}", tx_hash);
                }
                Err(e) => {
                    error!(
                        "Poll: failed to notify for tx {}: {}. Will retry in poller",
                        tx_hash, e
                    );
                }
            }
        }
        Ok(())
    }

    // Retry the pending notifications that failed to push to the external message bus
    pub async fn retry_pending_notifications(&self) -> Result<(usize, usize), eyre::Error> {
        let pending_txs = TransactionEntity::find()
            .filter(
                crate::models::transaction::Column::NotifyStatus
                    .eq(NotificationStatus::PENDING.as_str()),
            )
            .filter(crate::models::transaction::Column::Status.is_in(vec![
                TransactionStatus::SUCCEEDED.as_str(),
                TransactionStatus::OFF_CHAIN_FAILED.as_str(),
                TransactionStatus::MEMPOOL_FAILED.as_str(),
                TransactionStatus::ON_CHAIN_FAILED.as_str(),
            ]))
            .all(&self.db)
            .await?;

        let total = pending_txs.len();
        let mut retried = 0usize;
        for tx in pending_txs {
            if self.notifier.notify_transaction_status(&tx).await.is_ok() {
                let mut active_tx: crate::models::transaction::ActiveModel = tx.into();
                active_tx.notify_status = Set(NotificationStatus::SUCCESS.to_string());
                active_tx.update_time = Set(chrono::Utc::now().into());
                let _ = active_tx.update(&self.db).await;
                retried += 1;
            }
        }
        Ok((total, retried))
    }
}
