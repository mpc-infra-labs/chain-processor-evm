use crate::proto::{
    AssembleEvmTxRequest, AssembleEvmTxResponse, BroadcastEvmTxRequest, BroadcastEvmTxResponse,
    GetEvmTxByOrderNoRequest, GetEvmTxRequest, GetEvmTxResponse, PingRequest, PingResponse,
    chain_processor_service_server::ChainProcessorService,
};

use std::sync::Arc;

use crate::handlers;
use crate::services::eth_provider::EthProvider;

use sea_orm::DatabaseConnection;
use tonic::{Request, Response, Status};

pub struct ChainProcessor {
    pub db: DatabaseConnection,
    pub eth: Arc<EthProvider>,
}

impl ChainProcessor {
    pub fn new(db: DatabaseConnection, eth: Arc<EthProvider>) -> Self {
        Self { db, eth }
    }
}

#[tonic::async_trait]
impl ChainProcessorService for ChainProcessor {
    async fn ping(&self, request: Request<PingRequest>) -> Result<Response<PingResponse>, Status> {
        handlers::ping::handle(request).await
    }

    async fn assemble_evm_tx(
        &self,
        request: Request<AssembleEvmTxRequest>,
    ) -> Result<Response<AssembleEvmTxResponse>, Status> {
        handlers::assemble_evm_tx::handle(&self.db, self.eth.as_ref(), request).await
    }

    async fn broadcast_evm_tx(
        &self,
        request: Request<BroadcastEvmTxRequest>,
    ) -> Result<Response<BroadcastEvmTxResponse>, Status> {
        handlers::broadcast_evm_tx::handle(&self.db, self.eth.as_ref(), request).await
    }

    async fn get_evm_tx(
        &self,
        request: Request<GetEvmTxRequest>,
    ) -> Result<Response<GetEvmTxResponse>, Status> {
        handlers::get_evm_tx::handle(&self.db, request).await
    }

    async fn get_evm_tx_by_order_no(
        &self,
        request: Request<GetEvmTxByOrderNoRequest>,
    ) -> Result<Response<GetEvmTxResponse>, Status> {
        handlers::get_evm_tx_by_order_no::handle(&self.db, request).await
    }
}
