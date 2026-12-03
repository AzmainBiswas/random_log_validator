#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]


fn main() -> iced::Result {
    random_log_validator::iced_interface::run_gui()
}
