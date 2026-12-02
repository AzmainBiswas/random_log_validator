use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, BufWriter, Cursor, Write},
    path::PathBuf,
    process::ExitCode,
};

use std::sync::Arc;

use crate::{
    ValidateResult,
    cli_progress::ProgressBar,
    error::{Error, RandomLogParseError, Result},
};

pub struct Line<'a> {
    pub data: &'a [u8],
    pub curser: usize,
}

impl<'a> Line<'a> {
    pub fn new(line: &'a [u8]) -> Self {
        Self {
            data: line,
            curser: 0,
        }
    }

    pub fn next(&mut self) -> Option<u8> {
        if self.curser < self.data.len() {
            let byte = self.data[self.curser];
            self.curser += 1;
            Some(byte)
        } else {
            None
        }
    }

    pub fn peek(&self) -> Option<u8> {
        if self.curser < self.data.len() {
            let byte = self.data[self.curser];
            Some(byte)
        } else {
            None
        }
    }

    pub fn prev(&self) -> Option<u8> {
        if self.curser >= 1 {
            return Some(self.data[self.curser - 1]);
        }
        None
    }

    pub fn get_curser(&self) -> usize {
        self.curser
    }
}

enum Expected {
    Entry,
    EntryOrWin,
    CommaOrPound,
    None,
}

#[derive(Debug, Clone)]
pub struct LogValidator {
    pub total_win: u64,
    pub total_round: u64,
}

impl LogValidator {
    pub fn new() -> Self {
        Self {
            total_win: 0,
            total_round: 0,
        }
    }

    fn rais_error(line: &Line, message: String) -> Error {
        Error::RandomLogParseError(RandomLogParseError {
            line: line.data.to_vec(),
            error_column: line.curser,
            message: message,
        })
    }

    pub fn validate_single_line(&mut self, line: &[u8], check_win: bool) -> Result<()> {
        let mut line = Line::new(line.trim_ascii());
        if line.peek() == None {
            return Ok(());
        }

        self.total_round += 1; // increment the round

        // first parse round;
        if self.extract_number(&mut line).is_none() {
            return Err(Self::rais_error(&line, "Expected Round Number".to_string()));
        };

        self.consume_semicolon(&mut line)?;
        self.validate_round(&mut line, check_win)?;
        Ok(())
    }

    fn extract_number(&self, line: &mut Line) -> Option<usize> {
        let mut number: usize = 0;
        let mut found_digit = false;
        while let Some(ch) = line.peek() {
            if !ch.is_ascii_digit() {
                break;
            }

            found_digit = true;
            number = number
                .checked_mul(10)
                .and_then(|v| v.checked_add((ch - b'0') as usize))?;
            let _ = line.next();
        }

        if found_digit { Some(number) } else { None }
    }

    fn extract_code<'a>(&self, line: &mut Line<'a>) -> Option<&'a str> {
        let start = line.get_curser();
        let mut len = 0;
        let mut found_code = false;
        while let Some(ch) = line.peek() {
            if !ch.is_ascii_alphanumeric() && ch != b'_' {
                break;
            }

            found_code = true;
            len += 1;
            let _ = line.next();
        }

        if !found_code {
            return None;
        }

        std::str::from_utf8(&line.data[start..(start + len)]).ok()
    }

    fn consume_semicolon(&self, line: &mut Line) -> Result<()> {
        self.consume_char(line, b';')
    }

    fn consume_colon(&self, line: &mut Line) -> Result<()> {
        self.consume_char(line, b':')
    }

    fn consume_char(&self, line: &mut Line, ch: u8) -> Result<()> {
        match line.next() {
            Some(found) if found == ch => Ok(()),
            Some(found) => {
                line.curser -= 1;
                return Err(Self::rais_error(
                    line,
                    format!(
                        "Expected \"{}\" but found \"{}\"",
                        ch as char, found as char
                    ),
                ));
            }
            None => {
                line.curser -= 1;
                return Err(Self::rais_error(line, "Unexpected line end".to_string()));
            }
        }
    }

    fn validate_round(&mut self, line: &mut Line, check_win: bool) -> Result<()> {
        let mut last_was_win = false;
        let mut total_round_win = 0;
        let mut last_win = 0;
        let mut expected = Expected::Entry;
        while let Some(ch) = line.peek() {
            last_was_win = false;
            match expected {
                Expected::Entry if !ch.is_ascii_alphabetic() => {
                    return Err(Self::rais_error(line, "Expected a Entry Code".to_string()));
                }
                Expected::EntryOrWin if !ch.is_ascii_alphabetic() && ch != b'#' => {
                    return Err(Self::rais_error(
                        line,
                        "Expected a Entry Code or Win".to_string(),
                    ));
                }
                Expected::CommaOrPound if ch != b',' && ch != b'#' => {
                    return Err(Self::rais_error(
                        line,
                        "Expected \",\" or \"#\" here".to_string(),
                    ));
                }
                _ => {}
            }

            //TODO: for now it is non to avoid any error.
            expected = Expected::None;

            match ch {
                ch if ch.is_ascii_alphanumeric() => {
                    let Some(code) = self.extract_code(line) else {
                        return Err(Self::rais_error(line, "Expected code there".to_string()));
                    };

                    self.consume_colon(line)?;

                    let Some(number1) = self.extract_number(line) else {
                        return Err(Self::rais_error(line, "Expected code there".to_string()));
                    };
                    self.consume_colon(line)?;

                    let Some(number2) = self.extract_number(line) else {
                        return Err(Self::rais_error(line, "Expected a Number here".to_string()));
                    };

                    if number1 >= number2 {
                        return Err(Self::rais_error(
                            line,
                            format!("Number in code \"{}\" is not correct", code),
                        ));
                    }

                    expected = Expected::CommaOrPound;
                }
                b',' => {
                    let _ = line.next();
                    expected = Expected::Entry;
                }
                b'#' => {
                    let Some(prev) = line.prev() else {
                        return Err(Self::rais_error(
                            line,
                            "Unexpected Begenning of line".to_string(),
                        ));
                    };
                    let _ = line.next();
                    let Some(win) = self.extract_number(line) else {
                        return Err(Self::rais_error(line, "Expected number here".to_string()));
                    };
                    total_round_win += win;

                    if prev == b';' {
                        last_win += win;
                        last_was_win = true;
                    }
                    // TODO: determine what to expect. requirement is not clear for this.
                }
                b';' => {
                    let _ = self.consume_semicolon(line);
                    expected = Expected::EntryOrWin;
                }
                _ => {
                    return Err(Self::rais_error(
                        line,
                        format!("Unexpected chracter \"{}\"", ch as char),
                    ));
                }
            }
        }

        if !last_was_win {
            return Err(Self::rais_error(
                line,
                "Unable to find total round win".to_string(),
            ));
        }

        if total_round_win != 2 * last_win && check_win {
            return Err(Self::rais_error(
                line,
                format!("Wins are not matching please check the wins"),
            ));
        }

        self.total_win += last_win as u64;

        Ok(())
    }
}

pub fn random_log_validate_file(
    path: &PathBuf,
    check_win: bool,
    on_progress: &mut dyn FnMut(f32),
) -> Result<ValidateResult> {
    let file_size: u64 = fs::metadata(path)
        .map_err(|e| Error::IO(Arc::new(e)))?
        .len();
    let file = File::open(path).map_err(|e| Error::IO(Arc::new(e)))?;
    let reader = BufReader::with_capacity(10 << 10, file);
    random_log_validate(reader, file_size, check_win, on_progress)
}

pub fn random_log_validate_text(
    text: String,
    check_win: bool,
    on_progress: &mut dyn FnMut(f32),
) -> Result<ValidateResult> {
    let len = text.len() as u64;
    random_log_validate(Cursor::new(text), len, check_win, on_progress)
}

fn random_log_validate<R: BufRead>(
    mut reader: R,
    total_bytes: u64,
    check_win: bool,
    on_progress: &mut dyn FnMut(f32),
) -> Result<ValidateResult> {
    on_progress(0.0);
    let mut last_percent: u32 = 0;
    let mut processed: u64 = 0;
    let mut log_validator = LogValidator::new();
    let mut buf = Vec::<u8>::with_capacity(1024);

    while let Ok(size) = reader.read_until(b'\n', &mut buf) {
        if size == 0 {
            break;
        }

        log_validator.validate_single_line(&buf, check_win)?;
        processed += size as u64;
        let percent = ((processed * 100) / total_bytes.max(1)) as u32;
        if last_percent != percent {
            last_percent = percent;
            on_progress(percent as f32 / 100.0);
        }
        buf.clear();
    }

    on_progress(1.0);
    Ok(ValidateResult {
        parsed_round: Some(log_validator.total_round),
        parsed_win: Some(log_validator.total_win),
    })
}

//TODO: report error properly
pub fn _cli_validate_random_log(file_path: &str, buf_size: usize) -> ExitCode {
    let file_size: usize = fs::metadata(file_path)
        .expect("ERROR: unable to read the the metadata of the file")
        .len() as usize;
    let f = File::open(file_path).expect("ERROR: unable to open the file.");
    let mut reader = BufReader::with_capacity(buf_size, f);

    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());

    let mut processed: usize = 0;
    let mut progress = ProgressBar::new(file_size, 50);

    let mut log_validator = LogValidator::new();

    let mut buf = Vec::<u8>::with_capacity(1024);
    while let Ok(size) = reader.read_until(b'\n', &mut buf) {
        if size == 0 {
            break;
        }
        // out.write_all(b"\x1b[2KProcessing: ").expect("ERROR: unable to write to stdout.");
        // out.write_all(&buf).expect("ERROR: unable to write to stdout.");
        match log_validator.validate_single_line(&buf, false) {
            Err(_) => {
                return ExitCode::FAILURE;
            }
            _ => {}
        }

        processed += size;
        progress.process_bar(&mut out, processed, 2);

        buf.clear();
    }

    write!(out, "Total Round: {}\n", log_validator.total_round)
        .expect("ERROR: unable to write to stdout.");
    write!(out, "Total Win: {}\n", log_validator.total_win)
        .expect("ERROR: unable to write to stdout.");
    out.flush().expect("Unable to flush the stdout");
    ExitCode::SUCCESS
}
