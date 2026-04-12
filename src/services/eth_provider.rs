use crate::types::error::AppError;

use alloy::{
    network::Ethereum,
    primitives::{Address, TxHash},
    providers::{Provider, ProviderBuilder},
};
use std::str::FromStr;

pub struct EthProvider {
    inner: Box<dyn Provider<Ethereum> + Send + Sync>,
}

impl EthProvider {
    pub fn new(rpc_url: &str) -> Result<Self, AppError> {
        let url: url::Url = rpc_url
            .parse()
            .map_err(|e| AppError::Config(format!("Invalid RPC URL: {}", e)))?;
        let inner = ProviderBuilder::new().connect_http(url);
        Ok(Self {
            inner: Box::new(inner),
        })
    }

    pub async fn get_nonce(&self, address: &str) -> Result<u64, AppError> {
        let addr = Address::from_str(address)
            .map_err(|e| AppError::Validation(format!("Invalid address: {}", e)))?;
        let nonce = self
            .inner
            .get_transaction_count(addr)
            .pending()
            .await
            .map_err(|e| AppError::Rpc(format!("Failed to get nonce: {}", e)))?;
        Ok(nonce)
    }

    pub async fn get_gas_fee(&self) -> Result<(String, String), AppError> {
        let priority_fee = self
            .inner
            .get_max_priority_fee_per_gas()
            .await
            .map_err(|e| AppError::Rpc(format!("Failed to get priority fee: {}", e)))?;

        let base_fee = self
            .inner
            .get_gas_price()
            .await
            .map_err(|e| AppError::Rpc(format!("Failed to get gas price: {}", e)))?;

        // max_fee = base_fee * 2 + priority_fee（EIP-1559）
        let max_fee = base_fee * 2 + priority_fee;

        Ok((max_fee.to_string(), priority_fee.to_string()))
    }

    pub async fn send_raw_transaction(&self, tx_bytes: &[u8]) -> Result<(), AppError> {
        let _ = self
            .inner
            .send_raw_transaction(tx_bytes)
            .await
            .map_err(|e| AppError::Rpc(format!("Failed to broadcast raw transaction: {}", e)))?;
        Ok(())
    }

    pub async fn get_transaction_receipt(
        &self,
        tx_hash_hex: &str,
    ) -> Result<Option<bool>, AppError> {
        let hash = tx_hash_hex.strip_prefix("0x").unwrap_or(tx_hash_hex);
        let tx_hash = TxHash::from_str(hash)
            .map_err(|e| AppError::Validation(format!("Invalid tx_hash: {}", e)))?;
        let receipt = self
            .inner
            .get_transaction_receipt(tx_hash)
            .await
            .map_err(|e| AppError::Rpc(format!("Failed to get receipt: {}", e)))?;
        Ok(receipt.map(|r| r.status()))
    }

    pub async fn get_transaction(&self, tx_hash_hex: &str) -> Result<Option<()>, AppError> {
        let hash = tx_hash_hex.strip_prefix("0x").unwrap_or(tx_hash_hex);
        let tx_hash = TxHash::from_str(hash)
            .map_err(|e| AppError::Validation(format!("Invalid tx_hash: {}", e)))?;
        let tx = self
            .inner
            .get_transaction_by_hash(tx_hash)
            .await
            .map_err(|e| AppError::Rpc(format!("Failed to get transaction: {}", e)))?;
        Ok(tx.map(|_| ()))
    }
}
