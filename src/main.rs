use std::path::PathBuf;
use std::thread;

use iced::alignment::Horizontal;
use iced::event;
use iced::futures::{
    SinkExt,
    channel::{mpsc, oneshot},
};
use iced::keyboard::{self, Key};
use iced::widget::{
    Space, button, column, container, progress_bar, row, scrollable, text, text_editor, tooltip,
};
use iced::{Element, Length, Settings, Subscription, Task, Theme};

use crate::error::{Error, Result};
use crate::log_validator::{random_log_validate_file, random_log_validate_text};
use crate::screen_validator::{screen_log_validate_file, screen_log_validate_text};

mod cli_progress;
mod error;
mod log_validator;
mod screen_validator;

fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title(App::title)
        .resizable(true)
        .theme(App::theme)
        .subscription(App::subscription)
        .settings(Settings::default())
        .run()
}

struct App {
    is_dark: bool,
    content: text_editor::Content,
    random_log_messages: text_editor::Content,
    screen_log_messages: text_editor::Content,
    dropped_file: PathBuf,
    finished_file: Option<PathBuf>,
    progress: f32,
}

#[derive(Debug, Clone)]
enum Message {
    ToggleTheme,
    ContentAction(text_editor::Action),
    ClickedRandomLogBtn,
    ClickedScreenLogBtn,
    Clear,
    RandomLogAction(text_editor::Action),
    ScreenLogAction(text_editor::Action),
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
            content: text_editor::Content::new(),
            random_log_messages: text_editor::Content::new(),
            screen_log_messages: text_editor::Content::new(),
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

    fn clear_all(&mut self) {
        if self.progress > 0.0 && self.progress < 1.0 {
            return;
        }
        self.content = text_editor::Content::new();
        self.dropped_file.clear();
        self.clear_result();
    }

    fn clear_result(&mut self) {
        if self.progress > 0.0 && self.progress < 1.0 {
            return;
        }
        self.progress = 0.0;
        self.finished_file = None;
        self.random_log_messages = text_editor::Content::new();
        self.screen_log_messages = text_editor::Content::new();
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleTheme => {
                if self.is_dark {
                    self.is_dark = false
                } else {
                    self.is_dark = true
                }
                Task::none()
            }
            Message::Clear => {
                //TODO(azmain): check if any task is running. is not then only clean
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
                let droped = &self.dropped_file;
                let input_content = &self.content.text();
                gui_validate_log(droped, input_content, random_log_validate_file, random_log_validate_text)
            }
            Message::ClickedScreenLogBtn => {
                self.clear_result();
                let droped = &self.dropped_file;
                let input_content = &self.content.text();
                gui_validate_log(droped, input_content, screen_log_validate_file, screen_log_validate_text)
            }
            Message::LogValidationDone { log, file } => match log {
                Ok(log) => {
                    self.dropped_file.clear();

                    if log.parsed_win.is_some() {
                        let m = format!(
                            "Parsed Round: {}\nParsed win  : {}",
                            log.parsed_round.unwrap_or_default(),
                            log.parsed_win.unwrap_or_default()
                        );
                        self.random_log_messages = text_editor::Content::with_text(&m);
                    } else {
                        let m = format!("Parsed Round: {}", log.parsed_round.unwrap_or_default());
                        self.screen_log_messages = text_editor::Content::with_text(&m);
                    };

                    self.finished_file = file;
                    Task::none()
                }
                //TODO(azmain): handle properly.
                Err(e) => {
                    println!("{:?}", e);
                    Task::none()
                }
            },
            Message::ValidateProgress(p) => {
                self.progress = p;
                Task::none()
            }
            Message::RandomLogAction(action) => {
                if !action.is_edit() {
                    self.random_log_messages.perform(action);
                }
                Task::none()
            }
            Message::ScreenLogAction(action) => {
                if !action.is_edit() {
                    self.screen_log_messages.perform(action);
                }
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

        let log_input = text_editor(&self.content)
            .on_action(Message::ContentAction)
            .placeholder("random log / screen log text")
            .font(iced::Font::MONOSPACE)
            .padding(10);

        let busy = self.progress > 0.0 && self.progress < 1.0;

        let random_log_submit = action_button(
            "random log",
            "validate random log",
            busy,
            Message::ClickedRandomLogBtn,
        );
        let screen_log_submit = action_button(
            "screen log",
            "validate screen log",
            busy,
            Message::ClickedScreenLogBtn,
        );
        let droped_file: Element<'_, Message> = if self.dropped_file.is_empty() {
            Space::new().into()
        } else {
            let path = self.dropped_file.to_string_lossy();
            container(tooltip(
                container(text(path))
                    .style(container::bordered_box)
                    .padding(10),
                container("press random log or screen log")
                    .style(container::bordered_box)
                    .padding(10),
                tooltip::Position::FollowCursor,
            ))
            .center(Length::Fill)
            .into()
        };

        let button_container = container(
            row![random_log_submit, screen_log_submit]
                .spacing(10)
                .padding(10),
        )
        .center(Length::Fill);

        let progress = progress_bar(0.0..=1.0, self.progress);

        let r_message = message_box(
            &self.random_log_messages,
            "Random log message",
            self.finished_file.as_ref(),
            Message::RandomLogAction,
        );
        let s_message = message_box(
            &self.screen_log_messages,
            "Screen log message",
            self.finished_file.as_ref(),
            Message::ScreenLogAction,
        );

        let message_container = container(row![r_message, s_message].spacing(10)).padding(10);

        scrollable(
            column![
                container(theme_toggle)
                    .width(Length::Fill)
                    .align_x(Horizontal::Right),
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

// add title
fn message_box<'a>(
    content: &'a text_editor::Content,
    title: &'a str,
    file_path: Option<&'a PathBuf>,
    on_edit: impl Fn(text_editor::Action) -> Message + 'a,
) -> Element<'a, Message> {
    if content.is_empty() {
        return Space::new().into();
    }

    let file_container: Element<'a, Message> = match file_path {
        Some(p) => {
            let path = p.to_str().unwrap_or("can't conver to string");
            container(text(format!("File: {}", path)).font(iced::Font::MONOSPACE))
                .padding(10)
                .style(container::bordered_box)
                .into()
        }
        None => Space::new().into(),
    };

    column![
        //TODO(azmain): change the color based on errors
        text(title).size(20).style(text::primary),
        file_container,
        text_editor(content)
            .on_action(on_edit)
            .font(iced::Font::MONOSPACE)
            .height(iced::Length::Shrink)
    ]
    .spacing(10)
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
                let _ = output
                    .send(Message::LogValidationDone { log, file })
                    .await;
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
