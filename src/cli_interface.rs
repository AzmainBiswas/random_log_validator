use std::io::Write;
use std::{path::PathBuf, process::ExitCode};

use crate::general_types::ValidateResult;
use crate::general_types::{
    Error, RandomLogParseError, ScreenLogParseError, Result,
};
use crate::log_validator::random_log_validate_file;
use crate::screen_validator::screen_log_validate_file;

enum CliLogType {
    Random,
    Screen,
}

struct CliArgs {
    program: String,
    help: bool,
    log_type: Option<CliLogType>,
    win_check: bool,
    file_path: Option<String>,
}

pub fn cli_app(args: &mut Vec<String>) -> ExitCode {
    let args = cli_parse_arg(args);

    if args.help {
        cli_usage(&args.program);
        return ExitCode::FAILURE;
    }

    let path = match args.file_path.map(|f| PathBuf::from(f)) {
        Some(p) => p,
        None => {
            eprintln!("ERROR: please provide a file path");
            cli_usage(&args.program);
            return ExitCode::FAILURE;
        }
    };

    match args.log_type {
        Some(CliLogType::Random) => {
            return cli_validate_log(&path, 30, move |file_path, on_progress| {
                random_log_validate_file(file_path, args.win_check, on_progress)
            });
        }
        Some(CliLogType::Screen) => {
            return cli_validate_log(&path, 30, screen_log_validate_file);
        }
        None => {
            eprintln!("ERROR: proveide -r/-s for random log / screen log");
            cli_usage(&args.program);
            return ExitCode::FAILURE;
        }
    }
}

fn cli_parse_arg(cli_args: &mut Vec<String>) -> CliArgs {
    let mut args: CliArgs = CliArgs {
        program: cli_args.remove(0),
        help: false,
        log_type: None,
        win_check: true,
        file_path: None,
    };

    for arg in cli_args.into_iter() {
        if arg.starts_with("-") {
            match arg.as_str() {
                "-h" => args.help = true,
                "-r" => args.log_type = Some(CliLogType::Random),
                "-s" => args.log_type = Some(CliLogType::Screen),
                "-w" => args.win_check = false,
                _ => {
                    args.help = false;
                    args.log_type = None;
                    args.win_check = true;
                    args.file_path = None;
                }
            }
        } else {
            args.file_path = Some(arg.to_string());
        }
    }

    args
}

fn cli_usage(program: &str) {
    println!("USAGE: {} <OPTIONS> [file_path]", program);
    println!("     OPTIONS:");
    println!("             -r    validate random log file.");
    println!("             -s    validate screen log file.");
    println!("             -w    won't check wins for validate random log.");
    println!("             -h    help");
}

fn cli_progress(percent: f32, bar_len: u32, out: &mut std::io::StdoutLock<'_>) {
    let percent = percent.clamp(0.0, 1.0);
    let filled = (percent * bar_len as f32) as usize;
    let bar_len = bar_len as usize;
    let bar = "=".repeat(filled) + &" ".repeat(bar_len - filled);

    write!(out, "\x1b[2KProgress [{bar}] {:3.0}%\r", percent * 100.0)
        .expect("Failed to write progress");
    out.flush().expect("Failed to flush progress");
}

fn cli_validate_log<FnFile>(droped_path: &PathBuf, bar_len: u32, validate_file: FnFile) -> ExitCode
where
    FnFile: FnOnce(&PathBuf, &mut dyn FnMut(f32)) -> Result<ValidateResult> + Send + 'static,
{
    let stdout = std::io::stdout();
    let mut out_lock = stdout.lock();

    let stderr = std::io::stderr();
    let mut err_lock = stderr.lock();

    let mut on_progress = |p: f32| {
        cli_progress(p, bar_len, &mut out_lock);
    };

    match validate_file(droped_path, &mut on_progress) {
        Ok(ValidateResult {
            parsed_round,
            parsed_win,
        }) => {
            let round = parsed_round.expect("unable to extract total round.");
            out_lock.write(b"\n\n").expect("Failed to write to stdout");
            write!(out_lock, "Parsed Round: {round}\n").expect("Failed to write round number");
            if parsed_win.is_some() {
                write!(out_lock, "Parsed Win: {w}", w = parsed_win.unwrap())
                    .expect("Failed to write round win");
            }
        }
        Err(e) => {
            match e {
                Error::RandomLogParseError(err) => cli_write_random_log_error(err, &mut err_lock),
                Error::ScreenLogParserError(err) => cli_write_screen_log_error(err, &mut err_lock),
                Error::IO(err) => cli_write_error_msg(err.to_string(), &mut err_lock),
                Error::Other(err) => cli_write_error_msg(format!("(Other) {}", err), &mut err_lock),
                _ => cli_write_error_msg("unexpected error".to_string(), &mut err_lock),
            }
            return ExitCode::FAILURE;
        }
    }

    ExitCode::SUCCESS
}

fn cli_write_error_msg(err: String, err_out: &mut std::io::StderrLock<'_>) {
    err_out.write(b"\n").expect("Failed to write to stderr");
    write!(err_out, "\x1b[31mERROR:\x1b[0m {}\n", err).expect("Failed to write to stderr");
    err_out.flush().expect("Failed to flush stderr");
}

fn cli_write_screen_log_error(err: ScreenLogParseError, err_out: &mut std::io::StderrLock<'_>) {
    let text = std::str::from_utf8(&err.data).unwrap_or("<EOL>");
    let mut buf = String::with_capacity(256);
    if err.error_line != 0 {
        for (i, line) in text.lines().enumerate() {
            if i + 1 == err.error_line {
                buf.push_str("\x1b[31m");
                buf.push_str(line);
                buf.push('\n');
                let mut indicator: String = line
                    .chars()
                    .take(err.error_column.saturating_sub(1))
                    .map(|c| if c == '\t' { '\t' } else { '-' })
                    .collect();
                indicator.push('^');
                buf.push_str(&indicator);
                buf.push_str("\x1b[0m");
            } else {
                buf.push_str(line);
            }
            buf.push('\n');
        }
    } else {
    }

    err_out.write(b"\n\n").expect("Failed to write to stderr");
    write!(err_out, "{}", buf).expect("Failed to write to stderr");
    write!(err_out, "\x1b[31mERROR:\x1b[0m {}\n", err.message).expect("Failed to write to stderr");
    err_out.flush().expect("Failed to flush stderr");
}

fn cli_write_random_log_error(err: RandomLogParseError, err_out: &mut std::io::StderrLock<'_>) {
    let line = &err.line;
    let error_col = err.error_column.min(line.len());

    let (pre, rest) = line.split_at(error_col);
    let (bad, post) = rest.split_at(rest.len().min(1));

    let error_char = match bad.first() {
        Some(&b) => char::from(b).to_string(),
        None => "<EOL>".to_string(),
    };

    err_out.write(b"\n\n").expect("Failed to write to stderr");
    err_out.write_all(pre).expect("Failed to write to stderr");
    write!(err_out, "\n\x1b[31m{}\x1b[0m\n", error_char).expect("Failed to write to stderr");
    err_out.write_all(post).expect("Failed to write to stderr");
    write!(err_out, "\x1b[31mERROR:\x1b[0m {}\n", err.message).expect("Failed to write to stderr");
    err_out.flush().expect("Failed to flush stderr");
}
