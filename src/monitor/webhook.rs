use axum::{
    Router,
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use serde::Deserialize;
use std::sync::Arc;
use tracing::{error, info, warn};

use crate::monitor::{MonitorCore, TxEvent, TxStatusEvent};

pub struct WebhookState {
    pub core: Arc<MonitorCore>,
}

pub fn webhook_routes(state: Arc<WebhookState>) -> Router {
    Router::new()
        .route("/alchemy", get(|| async { StatusCode::OK }))
        .route("/alchemy", post(handle_webhook))
        .with_state(state)
}

#[derive(Debug, Deserialize)]
struct AlchemyWebhookPayload {
    #[serde(rename = "type")]
    event_type: Option<String>,
    event: Option<serde_json::Value>,
}

fn verify_alchemy_signature(raw_body: &[u8], signature: Option<&str>, signing_key: &str) -> bool {
    let Some(sig) = signature else {
        return false;
    };
    use hmac::Hmac;
    use hmac::Mac;
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;
    let mut mac = HmacSha256::new_from_slice(signing_key.as_bytes()).expect("HMAC key length");
    mac.update(raw_body);
    let result = mac.finalize();
    let hex_digest = hex::encode(result.into_bytes());
    constant_time_eq(hex_digest.as_bytes(), sig.as_bytes())
}

#[inline]
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn parse_alchemy_events(
    event_type: Option<&str>,
    event: Option<&serde_json::Value>,
) -> Option<Vec<(TxEvent, Option<String>)>> {
    let event_obj = event.and_then(|v| v.as_object())?;
    let type_str = event_type.unwrap_or("");
    let status = if type_str.to_uppercase().contains("MINED") || type_str == "ADDRESS_ACTIVITY" {
        TxStatusEvent::Mined
    } else {
        TxStatusEvent::Dropped
    };

    if let Some(activity) = event_obj.get("activity").and_then(|a| a.as_array()) {
        let mut out = Vec::with_capacity(activity.len());
        for item in activity {
            let item_obj = item.as_object()?;
            let tx_hash = item_obj
                .get("hash")
                .and_then(|h| h.as_str())
                .or_else(|| {
                    item_obj
                        .get("log")
                        .and_then(|l| l.get("transactionHash").and_then(|h| h.as_str()))
                })
                .map(str::to_string)?;
            let log_index = item_obj
                .get("logIndex")
                .or_else(|| item_obj.get("log").and_then(|l| l.get("logIndex")))
                .and_then(|v| v.as_str())
                .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
                .or_else(|| item_obj.get("log_index").and_then(|v| v.as_u64()));
            out.push((
                TxEvent {
                    tx_hash,
                    status,
                    log_index,
                },
                None,
            ));
        }
        if out.is_empty() {
            return None;
        }
        return Some(out);
    }

    let tx_hash = event_obj
        .get("transaction")
        .and_then(|t| t.get("hash").and_then(|h| h.as_str()))
        .or_else(|| event_obj.get("hash").and_then(|h| h.as_str()))
        .map(str::to_string)?;

    let revert_reason = event_obj
        .get("revertReason")
        .or_else(|| event_obj.get("revert_reason"))
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let log_index = event_obj
        .get("logIndex")
        .or_else(|| event_obj.get("log_index"))
        .and_then(|v| v.as_u64());

    let tx_event = TxEvent {
        tx_hash,
        status,
        log_index,
    };
    Some(vec![(tx_event, revert_reason)])
}

async fn handle_webhook(
    State(state): State<Arc<WebhookState>>,
    request: axum::extract::Request,
) -> impl IntoResponse {
    println!("[dev-debug] Handling webhook request: {:?}", request);
    let (parts, body) = request.into_parts();
    let raw_body = match axum::body::to_bytes(body, 1024 * 1024).await {
        Ok(b) => b,
        Err(e) => {
            error!("webhook body read error: {}", e);
            return (StatusCode::BAD_REQUEST, "Bad request body").into_response();
        }
    };

    let config = crate::constants::Constants::global();
    if let Some(signing_key) = &config.alchemy_signing_key {
        let sig = parts
            .headers
            .get("x-alchemy-signature")
            .and_then(|v| v.to_str().ok());
        if !verify_alchemy_signature(&raw_body, sig, signing_key) {
            warn!("Alchemy webhook signature verification failed");
            return (StatusCode::UNAUTHORIZED, "Invalid signature").into_response();
        }
    }

    let payload: AlchemyWebhookPayload = match serde_json::from_slice(&raw_body) {
        Ok(p) => p,
        Err(e) => {
            error!("webhook JSON parse error: {}", e);
            return (StatusCode::BAD_REQUEST, "Invalid JSON").into_response();
        }
    };

    let events = match parse_alchemy_events(payload.event_type.as_deref(), payload.event.as_ref()) {
        Some(parsed) => parsed,
        None => {
            warn!(
                "webhook payload missing event or tx hash: type={:?}, event_keys={:?}",
                payload.event_type,
                payload
                    .event
                    .as_ref()
                    .and_then(|e| e.as_object())
                    .map(|o| o.keys().cloned().collect::<Vec<_>>())
            );
            return (StatusCode::BAD_REQUEST, "Missing event or hash").into_response();
        }
    };

    for (tx_event, revert_reason) in events {
        if let Err(e) = state
            .core
            .process_tx_event(tx_event.clone(), revert_reason)
            .await
        {
            error!("process_tx_event failed: {}", e);
            return (StatusCode::INTERNAL_SERVER_ERROR, "Processing failed").into_response();
        }
        info!("Alchemy webhook processed tx_hash={}", tx_event.tx_hash);
    }
    (StatusCode::OK, "OK").into_response()
}
