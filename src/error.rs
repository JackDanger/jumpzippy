use std::io;
use thiserror::Error;

/// All errors produced by jumpzippy.
#[derive(Error, Debug)]
pub enum JumpzippyError {
    /// Wraps an underlying IO error.
    #[error("IO error: {0}")]
    Io(#[from] io::Error),

    /// Error from the lzma-rust2 BCJ backend (Phase 1).
    #[error("BCJ backend error: {0}")]
    Backend(String),
}

/// Convenience alias used throughout jumpzippy.
pub type JumpzippyResult<T> = Result<T, JumpzippyError>;
