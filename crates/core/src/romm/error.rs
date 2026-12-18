use thiserror::Error;

/// Failures from the RomM provider. Messages are written to be shown directly
/// in the UI and **never** include a token or request header value.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RommError {
    #[error("RomM server URL is invalid: {0}")]
    InvalidConfig(String),

    #[error("RomM Client API token is invalid: {0}")]
    InvalidToken(String),

    #[error("RomM rejected the token (401). Create a Client API Token in RomM and try again.")]
    Unauthorized,

    #[error(
        "RomM denied access (403). The Client API Token needs roms.read, platforms.read and assets.read."
    )]
    Forbidden,

    #[error("RomM is still showing its setup wizard; create an admin user in RomM first.")]
    SetupRequired,

    #[error("RomM is rate limiting requests; try again shortly.")]
    RateLimited { retry_after_seconds: Option<u64> },

    #[error("RomM is unreachable: {0}")]
    Unreachable(String),

    #[error("RomM did not respond in time.")]
    Timeout,

    #[error("RomM returned an error ({status}): {message}")]
    Server { status: u16, message: String },

    #[error("RomM returned an unexpected response: {0}")]
    InvalidResponse(String),

    #[error("OS keychain error: {0}")]
    Secret(String),

    #[error("local storage error: {0}")]
    Storage(String),
}

pub type Result<T, E = RommError> = std::result::Result<T, E>;
