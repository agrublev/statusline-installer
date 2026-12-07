mod cli;
mod original;
mod port;
mod units;

use std::ffi::OsString;
use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<OsString> = std::env::args_os().collect();
    let use_original = std::env::var_os("RUST_ANYTHING_MODE").is_some_and(|mode| mode == "old");
    if !use_original {
        port::run();
        return ExitCode::SUCCESS;
    }
    original::report_fallbacks();
    if !use_original && let Ok(matches) = cli::command().try_get_matches_from(&argv) {
        let (command, sub) = matches.subcommand().unwrap_or((cli::ROOT, &matches));
        if let Some(code) = units::dispatch(command, sub) {
            return code;
        }
    }
    original::run(&argv[1..])
}
