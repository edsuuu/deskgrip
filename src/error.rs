use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    InvalidArgument,
    PermissionDenied,
    Locked,
    BlockedBySystem,
    Unsupported,
    Stopped,
    ReadOnly,
    NotFound,
    Ambiguous,
    Timeout,
    Platform,
    NotImplemented,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidArgument => "invalid_argument",
            Self::PermissionDenied => "permission_denied",
            Self::Locked => "locked",
            Self::BlockedBySystem => "blocked_by_system",
            Self::Unsupported => "unsupported",
            Self::Stopped => "stopped",
            Self::ReadOnly => "read_only",
            Self::NotFound => "not_found",
            Self::Ambiguous => "ambiguous",
            Self::Timeout => "timeout",
            Self::Platform => "platform",
            Self::NotImplemented => "not_implemented",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub code: Code,
    pub message: String,
}

impl Error {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(Code::InvalidArgument, message)
    }

    pub fn not_implemented(what: &str) -> Self {
        Self::new(
            Code::NotImplemented,
            format!("{what} ainda não existe nesta versão"),
        )
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for Error {}
