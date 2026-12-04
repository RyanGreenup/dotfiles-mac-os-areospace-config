//! Command line entry point for `aerospace-helpers`.
//!
//! This crate stays thin: it parses arguments, calls into the
//! `aerospace_helpers` library and reports errors.

mod args;

use std::io;
use std::process::ExitCode;

use clap::{CommandFactory, Parser};

use crate::args::{Cli, Command};

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}: {error}", env!("CARGO_BIN_NAME"));
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), aerospace_helpers::Error> {
    if let Command::Completions { shell } = cli.command {
        clap_complete::generate(
            shell,
            &mut Cli::command(),
            env!("CARGO_BIN_NAME"),
            &mut io::stdout(),
        );
        return Ok(());
    }
    let mut helpers = aerospace_helpers::niri(cli.socket)?;
    match cli.command {
        Command::Focus { direction } => helpers.focus(direction.into()),
        Command::Move { direction } => helpers.move_window(direction.into()),
        Command::Nav { step } => helpers.nav(step.into()),
        Command::Send { step } => helpers.send(step.into()),
        Command::ConsumeOrExpel { direction } => helpers.consume_or_expel(direction.into()),
        Command::Expel => helpers.expel(),
        Command::Preset { axis } => helpers.preset(axis.into()),
        Command::Scratch { name } => helpers.scratch(&name),
        Command::SwapWorkspaces => helpers.swap_workspaces(),
        Command::Jump => helpers.jump(),
        Command::Apps => helpers.apps(),
        Command::Launcher => helpers.launcher(),
        Command::Kill => helpers.kill(),
        Command::ThemeToggle => helpers.theme_toggle(),
        Command::Note => helpers.note(),
        Command::Completions { .. } => unreachable!("handled above"),
    }
}
