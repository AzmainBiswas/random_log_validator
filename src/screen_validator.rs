use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, BufWriter, Cursor, Write},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
};

use serde::de::IgnoredAny;
use serde_json;

use crate::{
    ValidateResult,
    cli_progress::ProgressBar,
    error::{Error, Result, ScreenLogParserError},
};

pub struct ScreenValidator {
    total_round: u64,
    curser: usize,
    pub clear_buf: bool,
}

impl ScreenValidator {
    pub fn new() -> Self {
        Self {
            total_round: 0,
            curser: 0,
            clear_buf: false,
        }
    }

    fn rais_error(data: &[u8], line: usize, column: usize, msg: &str) -> Error {
        Error::ScreenLogParserError(ScreenLogParserError {
            data: data.to_vec(),
            error_line: line,
            error_column: column,
            message: msg.to_string(),
        })
    }

    pub fn capture_screen(&mut self, buf: &[u8]) -> Result<()> {
        self.clear_buf = false;
        if buf[self.curser] == b'=' {
            self.clear_buf = true;
            match self.extract_round_no(&buf[self.curser..]) {
                Err(Error::Other(e)) => {
                    let massage = format!("ERROR: unable to find round number: {}", e);
                    return Err(Self::rais_error(buf, 0, 0, &massage));
                }
                _ => {}
            };
        } else {
            self.curser = buf.len();
        }

        if !self.clear_buf {
            return Ok(());
        }

        match serde_json::from_slice::<IgnoredAny>(&buf[0..self.curser]) {
            Err(e) => {
                let massage = format!("Unable to parse screen: {}", e);
                return Err(Self::rais_error(buf, e.line(), e.column(), &massage));
            }
            _ => {}
        };

        self.curser = 0;
        self.total_round += 1;
        Ok(())
    }

    fn extract_round_no(&self, input: &[u8]) -> Result<u32> {
        let marker = b"Round";
        let pos = input
            .windows(marker.len())
            .position(|window| window == marker)
            .ok_or_else(|| Error::Other("missing Round"))?;

        let tail = &input[pos + marker.len()..];

        if !tail.first().is_some_and(u8::is_ascii_whitespace) {
            return Err(Error::Other("expected whitespace after Round"));
        }

        let start = tail
            .iter()
            .position(|b| !b.is_ascii_whitespace())
            .ok_or_else(|| Error::Other("missing number after Round"))?;

        let digits = &tail[start..];
        let len = digits.iter().take_while(|b| b.is_ascii_digit()).count();

        if len == 0 {
            return Err(Error::Other("missing number after Round"));
        }

        let number = std::str::from_utf8(&digits[..len])
            .map_err(|_| Error::Other("invalid number"))?
            .parse::<u32>()
            .map_err(|_| Error::Other("number out of range"))?;
        Ok(number)
    }

    pub fn _report_error(&self, buf: &[u8], massage: &str, line: usize) {
        let stderr = std::io::stderr();
        let mut err = BufWriter::new(stderr.lock());

        err.write_all(b"\x1b[31mERROR:\x1b[0m ")
            .expect("ERROR: unable to write to stderr");
        let mut lines = 0usize;
        for (_, ch) in buf.iter().enumerate() {
            if *ch == b'\n' {
                lines += 1;
            }

            if lines + 1 == line {
                err.write_all(b"\x1b[31m")
                    .expect("ERROR: unable to write to stderr");
            }
            err.write(&[*ch]).expect("ERROR: unable to write to stderr");
            if lines + 1 == line {
                err.write_all(b"\x1b[0m")
                    .expect("ERROR: unable to write to stderr");
            }
        }
        err.write(b"\n").expect("ERROR: unable to write to stderr");
        write!(err, "\x1b[31mERROR:\x1b[0m {}\n", massage)
            .expect("ERROR: unable to write to stderr");

        err.flush().expect("ERROR: unable to flush stderr");
    }
}

pub fn screen_log_validate_file(
    path: &PathBuf,
    on_progress: &mut dyn FnMut(f32),
) -> Result<ValidateResult> {
    let file_size = fs::metadata(path)
        .map_err(|e| Error::IO(Arc::new(e)))?
        .len();

    let file = File::open(path).map_err(|e| Error::IO(Arc::new(e)))?;
    let reader = BufReader::with_capacity(10 << 10, file);
    screen_log_validate(reader, file_size, on_progress)
}

pub fn screen_log_validate_text(
    text: String,
    on_progress: &mut dyn FnMut(f32),
) -> Result<ValidateResult> {
    let len = text.len() as u64;
    screen_log_validate(Cursor::new(text), len, on_progress)
}

fn screen_log_validate<R: BufRead>(
    mut reader: R,
    total_bytes: u64,
    on_progress: &mut dyn FnMut(f32),
) -> Result<ValidateResult> {
    on_progress(0.0);

    let mut last_percent = 0u32;
    let mut processed = 0u64;

    let mut screen_validator = ScreenValidator::new();
    let mut buf = Vec::<u8>::new();
    while let Ok(size) = reader.read_until(b'\n', &mut buf) {
        if size == 0 {
            break;
        }

        screen_validator.capture_screen(&buf)?;
        let percent = (processed * 100 / total_bytes.max(1)) as u32;
        if last_percent != percent {
            last_percent = percent;
            on_progress(percent as f32 / 100.0);
        }

        processed += size as u64;
        if screen_validator.clear_buf {
            buf.clear();
        }
    }

    let start = buf.len().saturating_sub(300);

    let mut buf_trash = Vec::with_capacity(304);
    if start != 0 {
        buf_trash.extend_from_slice(b"... ");
    }
    buf_trash.extend(
        buf[start..]
            .iter()
            .copied()
            .filter(|b| !b.is_ascii_whitespace()),
    );

    if buf_trash.len() != 0 {
        return Err(Error::ScreenLogParserError(ScreenLogParserError {
            data: buf_trash,
            error_line: 0,
            error_column: 0,
            message: "Could not parse screen log: No valid rounds detected.

Please verify that your log follows this structure for every round:
  <valid JSON>
  [===== Round 1 =====]"
                .to_string(),
        }));
    }

    on_progress(1.0);
    Ok(ValidateResult {
        parsed_round: Some(screen_validator.total_round),
        parsed_win: None,
    })
}

pub fn _validate_screens(file_path: &str, buf_size: usize) -> ExitCode {
    let file_size: usize = fs::metadata(file_path)
        .expect("ERROR: unable to read the the metadata of the file")
        .len() as usize;
    let f = File::open(file_path).expect("ERROR: unable to open the file.");
    let mut reader = BufReader::with_capacity(buf_size, f);

    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());

    let mut screen_validator = ScreenValidator::new();
    let mut progress = ProgressBar::new(file_size, 50);

    let mut buf = Vec::<u8>::with_capacity(1 << 10);
    let mut processed = 0usize;
    while let Ok(size) = reader.read_until(b'\n', &mut buf) {
        if size == 0 {
            break;
        }
        processed += size;

        match screen_validator.capture_screen(&buf) {
            Err(_) => {
                return ExitCode::FAILURE;
            }
            _ => {}
        }

        progress.process_bar(&mut out, processed, 2);

        if screen_validator.clear_buf {
            buf.clear(); //do not clear for every loop.
        }
    }
    write!(out, "Total Round {}", screen_validator.total_round)
        .expect("ERROR: unable to write to stdout");
    out.flush().expect("ERROR: unable to flush");
    ExitCode::SUCCESS
}
