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
use crate::log_validator::{LogValidator, random_log_validate_file, random_log_validate_text};

mod cli_progress;
mod error;
mod log_validator;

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
    random_log_finished: String,
    screen_log_finished: String,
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
    ValidationDone(Result<LogValidator>),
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
            random_log_finished: String::new(),
            screen_log_finished: String::new(),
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
            return
        }
        self.content = text_editor::Content::new();
        self.dropped_file.clear();
        self.clear_result();
    }

    fn clear_result(&mut self) {
        if self.progress > 0.0 && self.progress < 1.0 {
            return
        }
        self.progress = 0.0;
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

                gui_validate_random_log(droped, input_content)
            }
            Message::ClickedScreenLogBtn => {
                self.screen_log_messages =
                    text_editor::Content::with_text("screen log button pressed\n");
                Task::none()
            }
            Message::ValidationDone(done) => {
                //TODO: handle properly
                match done {
                    Ok(result) => {
                        self.random_log_messages = text_editor::Content::with_text(&format!(
                            "Parsed Round: {}\nParsed win  : {}",
                            result.total_round, result.total_win
                        ));
                        Task::none()
                    }
                    Err(e) => {
                        println!("{:?}", e);
                        Task::none()
                    }
                }
            }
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

        let random_log_submit = action_button(
            "random log",
            "validate random log",
            // None
            Some(Message::ClickedRandomLogBtn),
        );
        let screen_log_submit = action_button(
            "screen log",
            "validate screen log",
            // None
            Some(Message::ClickedScreenLogBtn),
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
            Message::RandomLogAction,
        );
        let s_message = message_box(
            &self.screen_log_messages,
            "Screen log message",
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

// button("random log").on_press_maybe(Some(Message::ClickedRandomLogBtn));
fn action_button<'a>(
    btn_name: &'a str,
    tips: &'a str,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    tooltip(
        button(btn_name).on_press_maybe(on_press).padding(10),
        container(tips).style(container::rounded_box).padding(10),
        tooltip::Position::Bottom,
    )
    .into()
}

// add title
fn message_box<'a>(
    content: &'a text_editor::Content,
    title: &'a str,
    on_edit: impl Fn(text_editor::Action) -> Message + 'a,
) -> Element<'a, Message> {
    if content.is_empty() {
        return Space::new().into();
    }

    column![
        //TODO(azmain): change the color based on errors.
        text(title).size(20).style(text::primary),
        text_editor(content)
            .on_action(on_edit)
            .font(iced::Font::MONOSPACE)
            .height(iced::Length::Shrink)
    ]
    .spacing(10)
    .into()
}

// async fn file_pick(title: &str) -> Option<Arc<String>> {
//     let handle = rfd::AsyncFileDialog::new()
//         .set_title(title)
//         .pick_file()
//         .await;
//
//     handle.map(|f| Arc::new(f.file_name()))
// }

fn gui_validate_random_log(droped_path: &PathBuf, input_content: &str) -> Task<Message> {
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
                    let _ = output.send(Message::ValidationDone(Err(e))).await;
                    return;
                }
            };

            let (done_tx, done_rx) = oneshot::channel::<Result<LogValidator>>();
            let mut progress_tx = output.clone();

            // os thread
            thread::spawn(move || {
                let on_progress = |p: f32| {
                    let _ = progress_tx.try_send(Message::ValidateProgress(p));
                };

                let result = match source {
                    Source::File(path_buf) => random_log_validate_file(&path_buf, on_progress),
                    Source::Text(text) => random_log_validate_text(text, on_progress),
                };

                let _ = done_tx.send(result);
            });

            if let Ok(result) = done_rx.await {
                let _ = output.send(Message::ValidationDone(result)).await;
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
