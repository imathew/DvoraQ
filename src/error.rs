use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum AppError {
    AlreadyRunning,
    Win32 {
        context: &'static str,
        source: String,
    },
}

impl AppError {
    pub fn win32(context: &'static str, source: impl Display) -> Self {
        Self::Win32 {
            context,
            source: source.to_string(),
        }
    }
}

impl Display for AppError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyRunning => f.write_str("DvoraQ is already running."),
            Self::Win32 { context, source } => write!(f, "{context}: {source}"),
        }
    }
}

impl std::error::Error for AppError {}

pub type AppResult<T> = Result<T, AppError>;
