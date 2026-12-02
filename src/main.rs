/*
MIT: Licence
Azmain Biswas

TODO:
    - [x] cli interface
    - [x] Show validation error.
    - [x] ERROR(azmain): if win are not present at the end, then also it will pass. fix that.
    - [x] add a button for checking wins.
    - [x] ERROR(azmain): if round number is not found. then it is not easing errors. in screen log
    - [ ] Logging System. bup the logs in a file (not nows).

*/

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;

use iced::event;
use iced::futures::{
    SinkExt,
    channel::{mpsc, oneshot},
};
use iced::keyboard::{self, Key};
use iced::widget::{
    Space, button, checkbox, column, container, progress_bar, row, scrollable, text, text_editor,
    tooltip,
};
use iced::{Element, Length, Settings, Subscription, Task, Theme};
use iced_selection::{rich_text, span};

use crate::error::{Error, RandomLogParseError, Result, ScreenLogParseError};
use crate::log_validator::{random_log_validate_file, random_log_validate_text};
use crate::screen_validator::{screen_log_validate_file, screen_log_validate_text};

mod cli_progress;
mod error;
mod log_validator;
mod screen_validator;

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        return cli_app(&mut args);
    }
    ExitCode::SUCCESS
}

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

fn cli_app(args: &mut Vec<String>) -> ExitCode {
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

fn main2() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title(App::title)
        .resizable(true)
        .theme(App::theme)
        .subscription(App::subscription)
        .settings(Settings::default())
        .run()
}

enum LogType {
    Random,
    Screen,
    ErrorRandomLog,
    ErrorScreenLog,
    IoLog,
}

struct App {
    is_dark: bool,
    is_busy: bool,
    check_win: bool,
    content: text_editor::Content,
    log_result: Option<ValidateResult>,
    log_type: Option<LogType>,
    random_log_error: Option<RandomLogParseError>,
    screen_log_error: Option<ScreenLogParseError>,
    io_error_message: Option<String>,
    dropped_file: PathBuf,
    finished_file: Option<PathBuf>,
    progress: f32,
}

#[derive(Debug, Clone)]
enum Message {
    ToggleTheme,
    ToggleWinCheck(bool),
    ContentAction(text_editor::Action),
    ClickedRandomLogBtn,
    ClickedScreenLogBtn,
    Clear,
    FileDropped(PathBuf),
    LogValidationDone {
        log: Result<ValidateResult>,
        file: Option<PathBuf>,
    },
    ValidateProgress(f32),
}

impl Default for App {
    fn default() -> Self {
        Self {
            is_dark: true,
            is_busy: false,
            check_win: true,
            content: text_editor::Content::new(),
            log_result: None,
            log_type: None,
            random_log_error: None,
            screen_log_error: None,
            io_error_message: None,
            dropped_file: PathBuf::new(),
            finished_file: None,
            progress: 0.0,
        }
    }
}

impl App {
    fn title(&self) -> String {
        "log validator".to_string()
    }

    // review(azmain): if the progress is half way and error occur then this will be failed.
    fn clear_all(&mut self) {
        if self.is_busy {
            return;
        }
        self.content = text_editor::Content::new();
        self.dropped_file.clear();
        self.clear_result();
    }

    // review(azmain): if the progress is half way and error occur then this will be failed.
    fn clear_result(&mut self) {
        if self.is_busy {
            return;
        }
        self.progress = 0.0;
        self.finished_file = None;
        self.log_result = None;
        self.log_type = None;
        self.io_error_message = None;
        self.random_log_error = None;
        self.screen_log_error = None;
        self.is_busy = false;
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleTheme => {
                self.is_dark = !self.is_dark;
                Task::none()
            }
            Message::ToggleWinCheck(check) => {
                self.check_win = check;
                Task::none()
            }
            Message::Clear => {
                self.clear_all();
                Task::none()
            }
            Message::ContentAction(action) => {
                self.clear_result();
                self.content.perform(action);
                Task::none()
            }
            Message::FileDropped(path_buf) => {
                self.clear_all();
                self.dropped_file = path_buf;
                Task::none()
            }
            Message::ClickedRandomLogBtn => {
                self.clear_result();
                self.log_type = Some(LogType::Random);
                self.is_busy = true;
                let check_win = self.check_win;
                let droped = &self.dropped_file;
                let input_content = &self.content.text();
                gui_validate_log(
                    droped,
                    input_content,
                    move |pathbuf, on_progress| {
                        random_log_validate_file(pathbuf, check_win, on_progress)
                    },
                    move |text, on_progress| random_log_validate_text(text, check_win, on_progress),
                )
            }
            Message::ClickedScreenLogBtn => {
                self.clear_result();
                self.log_type = Some(LogType::Screen);
                self.is_busy = true;
                let droped = &self.dropped_file;
                let input_content = &self.content.text();
                gui_validate_log(
                    droped,
                    input_content,
                    screen_log_validate_file,
                    screen_log_validate_text,
                )
            }
            Message::LogValidationDone { log, file } => {
                match log {
                    Ok(log) => {
                        self.dropped_file.clear();
                        self.log_result = Some(log);
                        self.finished_file = file;
                    }
                    Err(error) => {
                        match error {
                            Error::RandomLogParseError(random_log_parse_error) => {
                                self.random_log_error = Some(random_log_parse_error);
                                self.log_type = Some(LogType::ErrorRandomLog);
                            }
                            Error::ScreenLogParserError(screen_log_parser_error) => {
                                self.screen_log_error = Some(screen_log_parser_error);
                                self.log_type = Some(LogType::ErrorScreenLog);
                            }
                            Error::IO(io_error) => {
                                self.log_type = Some(LogType::IoLog);
                                self.io_error_message = Some(format!(
                                    "Error(IO): while in file: {e}",
                                    e = io_error.get_ref().unwrap()
                                ));
                            }
                            Error::Other(msg) => {
                                // it wont come here but still
                                self.log_type = Some(LogType::IoLog);
                                self.io_error_message = Some(format!("Error(other): {msg}",));
                            }
                            //TODO(azmain): put it in a log file
                            _ => {}
                        }
                    }
                }
                self.progress = 0.0;
                self.is_busy = false;
                Task::none()
            }
            Message::ValidateProgress(p) => {
                self.progress = p;
                Task::none()
            }
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        event::listen().filter_map(|event| match event {
            iced::Event::Keyboard(key_event) => Self::handel_key_event(key_event),
            iced::Event::Window(window_event) => match window_event {
                iced::window::Event::FileDropped(path_buf) => Some(Message::FileDropped(path_buf)),
                _ => None,
            },
            _ => None,
        })
    }

    fn handel_key_event(event: keyboard::Event) -> Option<Message> {
        let keyboard::Event::KeyPressed { key, modifiers, .. } = event else {
            return None;
        };

        match key.as_ref() {
            Key::Character("r") if modifiers.control() => Some(Message::ClickedRandomLogBtn),
            Key::Character("s") if modifiers.control() => Some(Message::ClickedScreenLogBtn),
            Key::Character("c") if modifiers.control() => Some(Message::Clear),
            _ => None,
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let theme_toggle = button("toggle theme").on_press(Message::ToggleTheme);
        let toggle_win_check = checkbox(self.check_win)
            .label("Win Check")
            .on_toggle(Message::ToggleWinCheck);
        let top_container = container(row![
            toggle_win_check,
            Space::new().width(Length::Fill),
            theme_toggle
        ]);

        let log_input = text_editor(&self.content)
            .on_action(Message::ContentAction)
            .placeholder("random log / screen log text")
            .wrapping(text::Wrapping::Glyph)
            .font(iced::Font::MONOSPACE)
            .min_height(100)
            .max_height(250)
            .padding(10);

        let random_log_submit = action_button(
            "random log",
            "validate random log",
            self.is_busy,
            Message::ClickedRandomLogBtn,
        );
        let screen_log_submit = action_button(
            "screen log",
            "validate screen log",
            self.is_busy,
            Message::ClickedScreenLogBtn,
        );
        let droped_file: Element<'_, Message> = if self.dropped_file.is_empty() {
            Space::new().into()
        } else {
            let path = self.dropped_file.display().to_string();
            container(tooltip(
                container(text(path))
                    .style(container::bordered_box)
                    .padding(10),
                container("press random log or screen log")
                    .style(container::bordered_box)
                    .padding(10),
                tooltip::Position::FollowCursor,
            ))
            .center_x(Length::Fill)
            .into()
        };

        let button_container = container(
            row![random_log_submit, screen_log_submit]
                .spacing(10)
                .padding(10),
        )
        .center_x(Length::Fill);

        let progress: Element<'_, Message> = if self.progress == 0.0 {
            Space::new().into()
        } else {
            progress_bar(0.0..=1.0, self.progress).girth(20).into()
        };

        let log_message = message_box(
            self.is_busy,
            &self.log_result,
            &self.log_type,
            &self.random_log_error,
            &self.screen_log_error,
            &self.io_error_message,
            self.finished_file.as_ref(),
            &self.theme(),
        );

        let message_container = container(log_message).padding(10);

        container(
            column![
                top_container,
                log_input,
                droped_file,
                button_container,
                progress,
                message_container
            ]
            .spacing(10)
            .padding(10),
        )
        .into()
    }

    fn theme(&self) -> Theme {
        if self.is_dark {
            Theme::Dark
        } else {
            Theme::Light
        }
    }
}

fn action_button<'a>(
    btn_name: &'a str,
    tips: &'a str,
    is_busy: bool,
    on_press: Message,
) -> Element<'a, Message> {
    tooltip(
        button(btn_name)
            .on_press_maybe(if is_busy { None } else { Some(on_press) })
            .padding(10),
        container(tips).style(container::rounded_box).padding(10),
        tooltip::Position::Bottom,
    )
    .into()
}

fn mk_title<'a>(
    title: &'a str,
    style: impl Fn(&Theme) -> iced::widget::text::Style + 'a,
) -> Element<'a, Message> {
    container(
        text(title)
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..iced::Font::MONOSPACE
            })
            .size(25)
            .style(style),
    )
    // .center_x(Length::Fill)
    .into()
}

//TODO(azmain): finish this
fn message_box<'a>(
    is_busy: bool,
    log_result: &'a Option<ValidateResult>,
    log_type: &'a Option<LogType>,
    random_log_error: &'a Option<RandomLogParseError>,
    screen_log_error: &'a Option<ScreenLogParseError>,
    other_error_massage: &'a Option<String>,
    file_path: Option<&'a PathBuf>,
    theme: &Theme,
) -> Element<'a, Message> {
    if log_type.is_none() || is_busy {
        return Space::new().into();
    }

    let file_name: Element<'a, Message> = match file_path {
        // TODO(azmian): file name clickable?
        // open crate -> open::that send massage
        Some(p) => {
            let path = p.display().to_string();
            container(text(format!("File: {}", path)).font(iced::Font::MONOSPACE))
                .padding(5)
                .style(container::bordered_box)
                .width(Length::Fill)
                .into()
        }
        None => Space::new().into(),
    };

    let title: Element<'a, Message> = match log_type {
        Some(LogType::Random) => mk_title("Random Log Message", text::primary),
        Some(LogType::Screen) => mk_title("Screen Log Message", text::primary),
        Some(LogType::ErrorRandomLog) => mk_title("Random Log Error", text::warning),
        Some(LogType::ErrorScreenLog) => mk_title("Screen Log Error", text::warning),
        None => Space::new().into(),
        _ => mk_title("Error", text::warning),
    };

    let log: Element<'a, Message> = if log_result.is_some() {
        mk_log_result(log_result.as_ref().unwrap())
    } else if random_log_error.is_some() {
        mk_random_log_error(random_log_error.as_ref().unwrap(), theme)
    } else if screen_log_error.is_some() {
        mk_screen_log_error(screen_log_error.as_ref().unwrap(), theme)
    } else if other_error_massage.is_some() {
        mk_other_error(other_error_massage.as_ref().unwrap(), theme)
    } else {
        mk_other_error("Error", theme)
    };

    column![title, file_name, log].spacing(10).into()
}

// io_error_massage: &Option<String>,
fn mk_other_error<'a>(msg: &'a str, theme: &Theme) -> Element<'a, Message> {
    let warning = theme.palette().warning;
    let mono = iced::Font::MONOSPACE;
    let bold = iced::Font {
        weight: iced::font::Weight::Bold,
        ..mono
    };

    let spans = vec![
        span("Error: ").font(bold).color(warning),
        span(msg).font(mono),
    ];

    container(
        scrollable(
            rich_text(spans)
                .on_link_click(iced::never)
                .wrapping(text::Wrapping::Glyph)
                .width(Length::Fill),
        )
        .width(Length::Fill),
    )
    .style(container::bordered_box)
    .padding(10)
    .into()
}

fn mk_screen_log_error<'a>(err: &'a ScreenLogParseError, theme: &Theme) -> Element<'a, Message> {
    let text = std::str::from_utf8(&err.data).unwrap_or("<EOL>");

    let warning = theme.palette().warning;
    let mono = iced::Font::MONOSPACE;
    let bold = iced::Font {
        weight: iced::font::Weight::Bold,
        ..mono
    };
    let mut spans = Vec::new();

    if err.error_line != 0 {
        for (i, line) in text.lines().enumerate() {
            if i + 1 == err.error_line {
                spans.push(span(line).font(bold).color(warning));
                spans.push(span("\n"));

                let mut indicator: String = line
                    .chars()
                    .take(err.error_column.saturating_sub(1))
                    .map(|c| if c == '\t' { '\t' } else { '-' })
                    .collect();
                indicator.push('^');
                spans.push(span(indicator).font(bold).color(warning));
            } else {
                spans.push(span(line).font(mono));
            }
            spans.push(span("\n"));
        }
    } else {
        spans.push(span(text).font(mono).color(warning))
    }
    spans.push(span("\n\n"));
    spans.push(span("Error: ").font(bold).color(warning));
    spans.push(span(&err.message).font(mono));

    container(
        scrollable(
            rich_text(spans)
                .on_link_click(iced::never)
                .wrapping(text::Wrapping::Glyph)
                .width(Length::Fill),
        )
        .width(Length::Fill),
    )
    .style(container::bordered_box)
    .padding(10)
    .into()
}

// random_log_error: &Option<RandomLogParseError>,
fn mk_random_log_error<'a>(err: &'a RandomLogParseError, theme: &Theme) -> Element<'a, Message> {
    let warning = theme.palette().warning;
    let bold = iced::Font {
        weight: iced::font::Weight::Semibold,
        ..iced::Font::MONOSPACE
    };
    let line = &err.line;
    let error_col = err.error_column.min(line.len());

    let (pre, rest) = line.split_at(error_col);
    let (bad, post) = rest.split_at(rest.len().min(1));

    let pre_err = std::str::from_utf8(&pre).unwrap();
    let post_err = std::str::from_utf8(&post).unwrap();

    let error_char = match bad.first() {
        Some(&b) => char::from(b).to_string(),
        None => "<EOL>".to_string(),
    };

    let spans = vec![
        span(pre_err).font(iced::Font::MONOSPACE),
        span(format!("\n{}\n", error_char))
            .font(bold)
            .color(warning),
        span(post_err).font(iced::Font::MONOSPACE),
        span("\n\n"),
        span("Error: ").font(bold).color(warning),
        span(&err.message).font(iced::Font::MONOSPACE),
        span(".").font(iced::Font::MONOSPACE),
    ];

    container(
        scrollable(
            rich_text(spans)
                .on_link_click(iced::never)
                .wrapping(text::Wrapping::Glyph)
                .width(Length::Fill),
        )
        .width(Length::Fill),
    )
    .style(container::bordered_box)
    .padding(10)
    .into()
}

// log_result: &Option<ValidateResult>,
fn mk_log_result<'a>(validate_result: &'a ValidateResult) -> Element<'a, Message> {
    let mut vec = Vec::new();

    vec.push(span("Parsed Round:").font(iced::Font {
        weight: iced::font::Weight::Semibold,
        ..iced::Font::MONOSPACE
    }));
    vec.push(span(" "));
    vec.push(span(format_number(validate_result.parsed_round.unwrap())));

    if validate_result.parsed_win.is_some() {
        vec.push(span("\n"));
        vec.push(span("Parsed Win  :").font(iced::Font {
            weight: iced::font::Weight::Bold,
            ..iced::Font::MONOSPACE
        }));

        vec.push(span(" "));
        vec.push(span(format_number(validate_result.parsed_win.unwrap())));
    }

    container(
        rich_text(vec)
            .font(iced::Font::MONOSPACE)
            .on_link_click(iced::never)
            .wrapping(text::Wrapping::Glyph)
            .width(Length::Fill),
    )
    .style(container::bordered_box)
    .padding(10)
    .into()
}

#[derive(Debug, Clone)]
pub struct ValidateResult {
    parsed_round: Option<u64>,
    parsed_win: Option<u64>,
}

fn gui_validate_log<FnFile, FnText>(
    droped_path: &PathBuf,
    input_content: &str,
    validate_file: FnFile,
    validate_text: FnText,
) -> Task<Message>
where
    FnFile: FnOnce(&PathBuf, &mut dyn FnMut(f32)) -> Result<ValidateResult> + Send + 'static,
    FnText: FnOnce(String, &mut dyn FnMut(f32)) -> Result<ValidateResult> + Send + 'static,
{
    // 1. check dropped path
    // 2. if dropped path is empty, check input content
    // 3. if input content is empty, file picker
    let dropped = droped_path.to_path_buf();
    let content = input_content.to_owned();

    Task::run(
        iced::stream::channel(100, |mut output: mpsc::Sender<Message>| async move {
            let source = match resolve_source(dropped, content).await {
                Ok(s) => s,
                Err(e) => {
                    let _ = output
                        .send(Message::LogValidationDone {
                            log: Err(e),
                            file: None,
                        })
                        .await;
                    return;
                }
            };

            let (done_tx, done_rx) =
                oneshot::channel::<(Result<ValidateResult>, Option<PathBuf>)>();
            let mut progress_tx = output.clone();

            // os thread
            thread::spawn(move || {
                let mut on_progress = |p: f32| {
                    let _ = progress_tx.try_send(Message::ValidateProgress(p));
                };

                let mut working_file = None;

                let result = match source {
                    Source::File(path_buf) => {
                        working_file = Some(path_buf);
                        validate_file(&working_file.as_ref().unwrap(), &mut on_progress)
                    }
                    Source::Text(text) => validate_text(text, &mut on_progress),
                };
                let _ = done_tx.send((result, working_file));
            });

            if let Ok((log, file)) = done_rx.await {
                let _ = output.send(Message::LogValidationDone { log, file }).await;
            }
        }),
        |msg| msg,
    )
}

enum Source {
    File(PathBuf),
    Text(String),
}

async fn resolve_source(dropped: PathBuf, content: String) -> Result<Source> {
    if !dropped.is_empty() {
        return Ok(Source::File(dropped));
    }

    if !content.is_empty() {
        return Ok(Source::Text(content));
    }

    let handle = rfd::AsyncFileDialog::new()
        .set_title("choose log file")
        .pick_file()
        .await
        .ok_or(Error::DialogClosed)?;

    Ok(Source::File(handle.path().to_path_buf()))
}

fn format_number(num: u64) -> String {
    let s = num.to_string();
    let formatted: String = s
        .chars()
        .rev()
        .enumerate()
        .flat_map(|(i, c)| {
            if i > 0 && i % 3 == 0 {
                vec![',', c]
            } else {
                vec![c]
            }
        })
        .collect::<String>()
        .chars()
        .rev()
        .collect();

    formatted
}
