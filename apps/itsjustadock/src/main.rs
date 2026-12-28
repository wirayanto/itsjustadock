#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! `ItsJustADock` Core Runner binary entrypoint (`P0-09`).
//!
//! Zero business logic lives here: parses CLI flags and delegates immediately
//! to [`itsjustadock::runner::run_core_runner`].

use std::process::ExitCode;

use itsjustadock::bootstrap::{CliAction, CliOptions, usage_text, version_text};
use itsjustadock::runner::run_core_runner;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match CliOptions::parse(args) {
        Ok(CliAction::PrintHelp) => {
            print!("{}", usage_text());
            ExitCode::SUCCESS
        }
        Ok(CliAction::PrintVersion) => {
            println!("{}", version_text());
            ExitCode::SUCCESS
        }
        Ok(CliAction::Run(opts)) => {
            let code = run_core_runner(opts);
            ExitCode::from(u8::try_from(code).unwrap_or(1))
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(2)
        }
    }
}
