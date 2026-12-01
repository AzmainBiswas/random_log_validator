use std::sync::Arc;

pub(crate) type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub struct RandomLogParseError {
    pub line: Vec<u8>, 
    pub error_column: usize, 
    pub message: String 
}

#[derive(Debug, Clone)]
pub struct ScreenLogParserError { 
    pub data: Vec<u8>, 
    pub error_line: usize, 
    pub error_column: usize, 
    pub maessage: String 
}

#[derive(Debug, Clone)]
pub enum Error {
    DialogClosed,
    IO(Arc<std::io::Error>),
    RandomLogParseError(RandomLogParseError),
    ScreenLogParserError(ScreenLogParserError),
    Other(&'static str)
}

