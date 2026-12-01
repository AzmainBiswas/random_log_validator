use std::sync::Arc;

pub(crate) type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub enum Error {
    DialogClosed,
    IO(Arc<std::io::Error>),
    RandomLogParseError {
        line: Vec<u8>,
        error_column: usize,
        message: String,
    },
    ScreenLogParserError {
        data: Vec<u8>,
        error_line: usize,
        error_column: usize,
        maessage: String,
    },
    Other(&'static str)
}

