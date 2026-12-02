/*
MIT: Licence
Azmain Biswas

TODO:
    - [ ] Logging System. bup the logs in a file (not nows).

*/

use std::process::ExitCode;

use crate::iced_interface::run_gui;
use crate::cli_interface::cli_app;

mod error;
mod log_validator;
mod screen_validator;
mod cli_interface;
mod iced_interface;

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        cli_app(&mut args)
    } else {
        run_gui()
    }
}


#[derive(Debug, Clone)]
pub struct ValidateResult {
    parsed_round: Option<u64>,
    parsed_win: Option<u64>,
}
