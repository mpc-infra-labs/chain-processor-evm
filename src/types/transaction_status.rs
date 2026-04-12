use thiserror::Error;

#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransactionStatus {
    CREATED,
    SIGNED,
    BROADCASTED,
    SUCCEEDED,
    OFF_CHAIN_FAILED,
    MEMPOOL_FAILED,
    ON_CHAIN_FAILED,
}

#[derive(Debug, Error)]
#[error("invalid state transition: {from} -> {to}")]
#[allow(dead_code)]
pub struct InvalidTransition {
    pub from: String,
    pub to: String,
}

impl TransactionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::CREATED => "created",
            Self::SIGNED => "signed",
            Self::BROADCASTED => "broadcasted",
            Self::SUCCEEDED => "succeeded",
            Self::OFF_CHAIN_FAILED => "off_chain_failed",
            Self::MEMPOOL_FAILED => "mempool_failed",
            Self::ON_CHAIN_FAILED => "on_chain_failed",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "created" => Some(Self::CREATED),
            "signed" => Some(Self::SIGNED),
            "broadcasted" => Some(Self::BROADCASTED),
            "succeeded" => Some(Self::SUCCEEDED),
            "off_chain_failed" => Some(Self::OFF_CHAIN_FAILED),
            "mempool_failed" => Some(Self::MEMPOOL_FAILED),
            "on_chain_failed" => Some(Self::ON_CHAIN_FAILED),
            _ => None,
        }
    }

    /// Returns (status, failure_reason). failure_reason is Some only when status is OFF_CHAIN_FAILED.
    pub fn from_broadcast_result(
        result: Result<(), crate::types::error::AppError>,
    ) -> Result<(Self, Option<String>), crate::types::error::AppError> {
        match result {
            Ok(_) => Ok((Self::BROADCASTED, None)),
            Err(crate::types::error::AppError::Rpc(err_msg)) => {
                let err_msg_lower = err_msg.to_lowercase();

                if err_msg_lower.contains("already known") {
                    return Ok((Self::BROADCASTED, None));
                }

                // 可重试的 RPC / 网络类错误：保持 SIGNED，由上游或 poller 重试
                let is_retryable = err_msg_lower.contains("timeout")
                    || err_msg_lower.contains("timed out")
                    || err_msg_lower.contains("connection refused")
                    || err_msg_lower.contains("connection reset")
                    || err_msg_lower.contains("network")
                    || err_msg_lower.contains("unreachable")
                    || err_msg_lower.contains("temporarily unavailable")
                    || err_msg_lower.contains("try again");

                if is_retryable {
                    return Err(crate::types::error::AppError::Rpc(err_msg));
                }

                // 其余不可挽回的广播失败：记为 OFF_CHAIN_FAILED 终态，携带 RPC 错误信息
                Ok((Self::OFF_CHAIN_FAILED, Some(err_msg)))
            }
            Err(e) => Err(e),
        }
    }
}

impl std::fmt::Display for TransactionStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
