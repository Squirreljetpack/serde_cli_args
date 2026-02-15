use serde::de;
use std::fmt::Display;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    #[error("Missing value for key")]
    MissingValue,
    #[error("Parse error {1} (index {0}): {2}")]
    ParseError(usize, String, String),

    #[error("OOB encountered parsing key: {0}.")]
    OOB(String),

    #[error("Sequence collision")]
    SequenceCollision,

    #[error("Trailing Dash")]
    TrailingDash,
}

impl de::Error for Error {
    fn custom<T: Display>(msg: T) -> Self {
        Error::Message(msg.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
