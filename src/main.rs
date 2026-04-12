use std::sync::Arc;
use tonic::transport::Server;
use tonic_reflection::server::Builder as ReflectionBuilder;

mod constants;
mod handlers;
mod models;
mod monitor;
pub mod proto;
mod services;
mod types;

use constants::Constants;
use monitor::webhook;
use proto::FILE_DESCRIPTOR_SET;
use proto::chain_processor_impl::ChainProcessor;
use proto::chain_processor_service_server::ChainProcessorServiceServer;
use sea_orm::Database;
use services::eth_provider::EthProvider;
use services::rabbitmq::RabbitMQPublisher;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = Constants::global();

    let db = Database::connect(&config.database_url).await?;
    let db_monitor = Database::connect(&config.database_url).await?;
    let eth = Arc::new(EthProvider::new(&config.eth_rpc_url)?);

    // RabbitMQ for monitor notifier
    let publisher = Arc::new(RabbitMQPublisher::connect().await?);
    let notifier = Arc::new(monitor::notifier::RabbitMQNotifier::new(publisher));
    let monitor_core = Arc::new(monitor::MonitorCore::new(db_monitor, notifier));

    let poller = monitor::poller::Poller::new(Arc::clone(&monitor_core), Arc::clone(&eth));
    tokio::spawn(async move {
        poller.run().await;
    });

    let grpc_addr = format!("0.0.0.0:{}", config.grpc_port).parse()?;
    let svc = ChainProcessor::new(db, eth);

    let http_port = &config.http_port;
    let http_listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", http_port))
        .await
        .expect("HTTP bind");
    let webhook_app =
        webhook::webhook_routes(Arc::new(webhook::WebhookState { core: monitor_core }));

    println!(
        "ChainProcessor started: gRPC at {}, HTTP (webhook) at {}",
        grpc_addr, http_port
    );

    let reflection_svc = ReflectionBuilder::configure()
        .register_encoded_file_descriptor_set(FILE_DESCRIPTOR_SET)
        .build_v1()
        .expect("failed to build reflection service");

    let grpc_server = Server::builder()
        .add_service(reflection_svc)
        .add_service(ChainProcessorServiceServer::new(svc))
        .serve(grpc_addr);

    let http_server = axum::serve(http_listener, webhook_app);

    tokio::select! {
        r = grpc_server => r?,
        r = http_server => r?,
    }

    Ok(())
}
