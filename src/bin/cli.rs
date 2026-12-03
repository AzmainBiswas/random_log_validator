use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().collect();
    random_log_validator::cli_interface::cli_app(&mut args)
}
