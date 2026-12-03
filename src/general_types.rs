use std::sync::Arc;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub struct RandomLogParseError {
    pub line: Vec<u8>,
    pub error_column: usize,
    pub message: String
}

#[derive(Debug, Clone)]
pub struct ScreenLogParseError {
    pub data: Vec<u8>,
    pub error_line: usize,
    pub error_column: usize,
    pub message: String
}

#[derive(Debug, Clone)]
pub enum Error {
    _DialogClosed,
    IO(Arc<std::io::Error>),
    RandomLogParseError(RandomLogParseError),
    ScreenLogParserError(ScreenLogParseError),
    Other(&'static str)
}

#[derive(Debug, Clone)]
pub struct ValidateResult {
    pub parsed_round: Option<u64>,
    pub parsed_win: Option<u64>,
}
