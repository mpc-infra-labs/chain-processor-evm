#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbTxType {
    NativeTransfer,
    Erc20Transfer,
    Erc20Approve,
    ContractCall,
}

impl DbTxType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NativeTransfer => "native_transfer",
            Self::Erc20Transfer => "erc20_transfer",
            Self::Erc20Approve => "erc20_approve",
            Self::ContractCall => "contract_call",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "erc20_transfer" => Self::Erc20Transfer,
            "erc20_approve" => Self::Erc20Approve,
            "contract_call" => Self::ContractCall,
            _ => Self::NativeTransfer,
        }
    }
}
