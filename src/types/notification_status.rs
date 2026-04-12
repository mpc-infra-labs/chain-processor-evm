use std::fmt;

#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationStatus {
    PENDING,
    SUCCESS,
    #[allow(dead_code)]
    FAILED,
}

impl NotificationStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PENDING => "pending",
            Self::SUCCESS => "success",
            Self::FAILED => "failed",
        }
    }

    #[allow(dead_code)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::PENDING),
            "success" => Some(Self::SUCCESS),
            "failed" => Some(Self::FAILED),
            _ => None,
        }
    }
}

impl fmt::Display for NotificationStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
