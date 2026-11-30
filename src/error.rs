use std::sync::Arc;

pub(crate) type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub enum Error {
    DialogClosed,
    IO(Arc<std::io::Error>),
    LogParseError {
        line: Vec<u8>,
        error_column_number: usize,
        message: String,
    },
}

