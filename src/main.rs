use iced::Event::Keyboard;
use iced::alignment::Horizontal;
use iced::widget::{Space, button, column, text, container, row, scrollable, text_editor, tooltip};
use iced::{Element, Length, Settings, Subscription, Task, Theme};
use iced::keyboard::{self, Key};

fn main() -> iced::Result {
    iced::application(
        App::default,
        App::update,
        App::view,
    )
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
}

impl Default for App {
    fn default() -> Self {
        Self {
            is_dark: true,
            content: text_editor::Content::new(),
            random_log_messages: text_editor::Content::new(),
            screen_log_messages: text_editor::Content::new(),
        }
    }
}

impl App {
    fn title(&self) -> String {
        "log validator".to_string()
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
                self.content = text_editor::Content::new();
                self.random_log_messages = text_editor::Content::new();
                self.screen_log_messages = text_editor::Content::new();
                Task::none()
            }
            Message::ContentAction(action) => {
                self.content.perform(action);
                Task::none()
            }
            Message::ClickedRandomLogBtn => {
                self.random_log_messages = text_editor::Content::with_text("random log button pressed\n");
                Task::none()
            }
            Message::ClickedScreenLogBtn => {
                self.screen_log_messages = text_editor::Content::with_text("screen log button pressed\n");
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
        keyboard::listen().filter_map(Self::handel_key_event)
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
            Some(Message::ClickedRandomLogBtn)
        );
        let screen_log_submit = action_button(
            "screen log",
            "validate screen log",
            // None
            Some(Message::ClickedScreenLogBtn)
        );
        let button_container = container(
            row![random_log_submit, screen_log_submit]
                .spacing(10)
                .padding(10),
        )
        .center(Length::Fill);

        let r_message = message_box(&self.random_log_messages, "Random log message", Message::RandomLogAction);
        let s_message = message_box(&self.screen_log_messages, "Screen log message", Message::ScreenLogAction);

        let message_container = container(row![r_message, s_message].spacing(10)).padding(10);

        scrollable(
            column![
                container(theme_toggle)
                    .width(Length::Fill)
                    .align_x(Horizontal::Right),
                log_input,
                button_container,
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
fn action_button<'a>(btn_name: &'a str, tips: &'a str, on_press: Option<Message>) -> Element<'a, Message> {
    tooltip(
        button(btn_name).on_press_maybe(on_press).padding(10),
        container(tips).style(container::bordered_box).padding(10),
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
