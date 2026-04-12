use std::sync::OnceLock;

pub static CONFIG: OnceLock<Constants> = OnceLock::new();

#[derive(Debug)]
pub struct Constants {
    pub database_url: String,
    pub eth_rpc_url: String,
    pub http_port: String,
    pub grpc_port: String,
    pub rabbitmq_url: String,
    pub rabbitmq_tx_status_queue: String,
    pub alchemy_signing_key: Option<String>,
    pub poll_interval_secs: u64,
}

impl Constants {
    pub fn load() -> Self {
        dotenvy::dotenv().ok();

        let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
        let eth_rpc_url = std::env::var("ETH_RPC_URL").expect("ETH_RPC_URL must be set");
        let http_port = std::env::var("HTTP_PORT").unwrap_or_else(|_| "8080".to_string());
        let grpc_port = std::env::var("GRPC_PORT").unwrap_or_else(|_| "50051".to_string());
        let rabbitmq_url = std::env::var("RABBITMQ_URL").expect("RABBITMQ_URL must be set");
        let rabbitmq_tx_status_queue = std::env::var("RABBITMQ_TX_STATUS_QUEUE")
            .unwrap_or_else(|_| "chain_processor.tx_status_queue".to_string());
        let alchemy_signing_key = std::env::var("ALCHEMY_SIGNING_KEY").ok();
        let poll_interval_secs = std::env::var("POLL_INTERVAL_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(60);

        Self {
            database_url,
            eth_rpc_url,
            http_port,
            grpc_port,
            rabbitmq_url,
            rabbitmq_tx_status_queue,
            alchemy_signing_key,
            poll_interval_secs,
        }
    }

    pub fn global() -> &'static Self {
        CONFIG.get_or_init(Self::load)
    }
}
