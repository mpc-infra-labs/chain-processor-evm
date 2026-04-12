//! Dev-only: 一键走完整流程（Assemble -> 签名 -> Broadcast -> Get）。
//!
//! 用法:
//!   cargo run --bin dev_sign_broadcast
//!   cargo run --bin dev_sign_broadcast -- native
//!   cargo run --bin dev_sign_broadcast -- erc20
//!
//! 说明:
//! - 所有测试参数写死在本文件顶部常量。
//! - 本地服务先启动（默认连接 http://127.0.0.1:50051）。

use alloy::primitives::B256;
use alloy::signers::local::PrivateKeySigner;
use alloy::signers::SignerSync;
use tokio::time::{Duration, sleep};
use tonic::Request;

mod proto {
    tonic::include_proto!("chain_processor");
}

use proto::chain_processor_service_client::ChainProcessorServiceClient;
use proto::{
    AssembleEvmTxRequest, BroadcastEvmTxRequest, Erc20TransferAction, GetEvmTxRequest,
    NativeTransferAction, TxType, assemble_evm_tx_request,
};

const MODE_DEFAULT: &str = "native";
const DEV_GRPC_URL: &str = "http://127.0.0.1:50051";

// -------- hardcoded test vectors --------
const CHAIN_ID: u64 = 11155111; // sepolia
const MAX_FEE_PER_GAS: u128 = 30_000_000_000;
const MAX_PRIORITY_FEE_PER_GAS: u128 = 1_000_000_000;

const NATIVE_TO: &str = "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045";
const NATIVE_AMOUNT_WEI: &str = "1000000000000000"; // 0.001 ETH

// Sepolia USDC 示例地址（你可以替换为自己的）
const ERC20_TOKEN: &str = "0x1c7d4b196cb0c7b01d743fbc6116a902379c7238";
const ERC20_TO: &str = "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045";
const ERC20_AMOUNT: &str = "100000"; // 1 USDC (6 decimals)

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let private_key = match std::env::var("DEV_PRIVATE_KEY") {
        Ok(k) => k,
        Err(_) => {
            eprintln!("DEV_PRIVATE_KEY not set in .env");
            std::process::exit(1);
        }
    };

    let mode = std::env::args()
        .nth(1)
        .unwrap_or_else(|| MODE_DEFAULT.to_string());

    let signer: PrivateKeySigner = match private_key.parse() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Invalid DEV_PRIVATE_KEY: {}", e);
            std::process::exit(1);
        }
    };

    let grpc_url = std::env::var("DEV_GRPC_URL").unwrap_or_else(|_| DEV_GRPC_URL.to_string());
    let mut client = match ChainProcessorServiceClient::connect(grpc_url.clone()).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("connect grpc failed ({}): {}", grpc_url, e);
            std::process::exit(1);
        }
    };

    let assemble_req = match mode.as_str() {
        "native" => AssembleEvmTxRequest {
            order_no: format!("dev-native-{}", chrono::Utc::now().timestamp()),
            chain_id: CHAIN_ID,
            from_address: format!("{:?}", signer.address()),
            max_fee_per_gas: Some(MAX_FEE_PER_GAS.to_string()),
            max_priority_fee_per_gas: Some(MAX_PRIORITY_FEE_PER_GAS.to_string()),
            r#type: TxType::NativeTransfer as i32,
            action: Some(assemble_evm_tx_request::Action::NativeTransfer(
                NativeTransferAction {
                    to_address: NATIVE_TO.to_string(),
                    amount_wei: NATIVE_AMOUNT_WEI.to_string(),
                },
            )),
        },
        "erc20" => AssembleEvmTxRequest {
            order_no: format!("dev-erc20-{}", chrono::Utc::now().timestamp()),
            chain_id: CHAIN_ID,
            from_address: format!("{:?}", signer.address()),
            max_fee_per_gas: Some(MAX_FEE_PER_GAS.to_string()),
            max_priority_fee_per_gas: Some(MAX_PRIORITY_FEE_PER_GAS.to_string()),
            r#type: TxType::Erc20Transfer as i32,
            action: Some(assemble_evm_tx_request::Action::Erc20Transfer(
                Erc20TransferAction {
                    token_address: ERC20_TOKEN.to_string(),
                    to_address: ERC20_TO.to_string(),
                    amount: ERC20_AMOUNT.to_string(),
                    token_decimals: Some(6),
                },
            )),
        },
        _ => {
            eprintln!("Unsupported mode: {}", mode);
            print_usage_and_exit();
        }
    };

    let assemble_resp = match client.assemble_evm_tx(Request::new(assemble_req)).await {
        Ok(r) => r.into_inner(),
        Err(e) => {
            eprintln!("AssembleEvmTx failed: {}", e);
            std::process::exit(1);
        }
    };

    let payload_hash = parse_b256(&assemble_resp.payload_hash, "payload_hash");
    let sig = signer.sign_hash_sync(&payload_hash).unwrap_or_else(|e| {
        eprintln!("sign payload_hash failed: {}", e);
        std::process::exit(1);
    });

    let r_hex = format!("0x{}", alloy::hex::encode(sig.r().to_be_bytes::<32>()));
    let s_hex = format!("0x{}", alloy::hex::encode(sig.s().to_be_bytes::<32>()));
    let v = if sig.v() { 1u32 } else { 0u32 };

    println!("mode = {}", mode);
    println!("tx_id = {}", assemble_resp.tx_id);
    println!("payload_hash = {}", assemble_resp.payload_hash);
    println!("r = {}", r_hex);
    println!("s = {}", s_hex);
    println!("v = {}", v);

    let broadcast_resp = match client
        .broadcast_evm_tx(Request::new(BroadcastEvmTxRequest {
            tx_id: assemble_resp.tx_id.clone(),
            r: r_hex,
            s: s_hex,
            v,
        }))
        .await
    {
        Ok(r) => r.into_inner(),
        Err(e) => {
            eprintln!("BroadcastEvmTx failed: {}", e);
            std::process::exit(1);
        }
    };

    println!("broadcast_status = {}", broadcast_resp.status);
    println!("tx_hash = {}", broadcast_resp.tx_hash);

    for _ in 0..5 {
        let get_resp = client
            .get_evm_tx(Request::new(GetEvmTxRequest {
                tx_id: assemble_resp.tx_id.clone(),
            }))
            .await;
        match get_resp {
            Ok(r) => {
                let body = r.into_inner();
                println!("current_status = {}", body.status);
                println!("notify_status = {}", body.notify_status);
            }
            Err(e) => {
                eprintln!("GetEvmTx failed: {}", e);
            }
        }
        sleep(Duration::from_secs(2)).await;
    }
}

fn parse_b256(raw: &str, field: &str) -> B256 {
    let hash_str = raw.trim().trim_start_matches("0x");
    match hex::decode(hash_str) {
        Ok(buf) if buf.len() == 32 => {
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&buf);
            B256::from(arr)
        }
        _ => {
            eprintln!("Invalid {} (expected 32-byte hex, with or without 0x prefix)", field);
            std::process::exit(1);
        }
    }
}

fn print_usage_and_exit() -> ! {
    eprintln!("Usage:");
    eprintln!("  dev_sign_broadcast            # default native");
    eprintln!("  dev_sign_broadcast native");
    eprintln!("  dev_sign_broadcast erc20");
    eprintln!("  dev_sign_broadcast hash");
    std::process::exit(1);
}
