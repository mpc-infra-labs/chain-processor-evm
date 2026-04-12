use std::sync::Arc;
use std::time::Duration;
use tracing::{error, info, warn};

use crate::monitor::MonitorCore;
use crate::services::eth_provider::EthProvider;

pub struct Poller {
    core: Arc<MonitorCore>,
    eth: Arc<EthProvider>,
    interval_secs: u64,
}

impl Poller {
    pub fn new(core: Arc<MonitorCore>, eth: Arc<EthProvider>) -> Self {
        let interval_secs = crate::constants::Constants::global().poll_interval_secs;
        Self::with_interval(core, eth, interval_secs)
    }

    pub fn with_interval(
        core: Arc<MonitorCore>,
        eth: Arc<EthProvider>,
        interval_secs: u64,
    ) -> Self {
        Self {
            core,
            eth,
            interval_secs,
        }
    }

    pub async fn run(&self) {
        let mut interval = tokio::time::interval(Duration::from_secs(self.interval_secs));
        interval.tick().await; // first tick fires immediately, skip it
        loop {
            interval.tick().await;
            println!("[dev-debug] Poller tick");

            if let Err(e) = self
                .core
                .poll_broadcasted_and_update(self.eth.as_ref())
                .await
            {
                warn!("Poller poll_broadcasted_and_update failed: {}", e);
            }

            if let Err(e) = self.core.retry_signed_transactions(self.eth.as_ref()).await {
                warn!("Poller retry_signed_transactions failed: {}", e);
            }

            match self.core.retry_pending_notifications().await {
                Ok((total, retried)) => {
                    if total > 0 {
                        info!(
                            "Poller retry_pending_notifications: {} pending, {} notified",
                            total, retried
                        );
                    }
                }
                Err(e) => {
                    error!("Poller retry_pending_notifications failed: {}", e);
                }
            }
        }
    }
}
