use std::fmt;

#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Service {
    #[allow(dead_code)]
    CHAIN_PROCESSOR,
    COORDINATOR,
}

impl Service {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::CHAIN_PROCESSOR => "chain-processor",
            Self::COORDINATOR => "coordinator",
        }
    }
}

impl fmt::Display for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
