//! `kreo-hub`: the command line of kreo-hub-linux.
//!
//! The commands and exit codes follow `docs/spec/cli.md`. `xtask` renders the man page and the
//! completions from [`command`].

mod bus;
mod cli;
mod doctor;
mod error;
mod get;

use std::io::{self, Write};
use std::process::ExitCode;

use anyhow::Context;
use clap::{CommandFactory, Parser};
use kreo_hub_wine::{Paths, SetupOptions, Wine};

use crate::cli::{Cli, Command};
use crate::error::InvalidArgument;

/// Returns the command definition.
pub fn command() -> clap::Command {
    Cli::command()
}

/// Parses the arguments, runs the command and returns the exit code.
pub fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli.command) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error:#}");
            if error.is::<InvalidArgument>() {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

fn run(command: Command) -> anyhow::Result<ExitCode> {
    let mut stdout = io::stdout().lock();
    match command {
        Command::Setup {
            installer,
            skip_verify,
        } => {
            let paths = Paths::from_env().context(error::NO_HOME)?;
            let options = SetupOptions {
                installer,
                skip_verify,
            };
            kreo_hub_wine::setup(&paths, Wine::from_env().as_ref(), &options, &mut stdout)?;
        }
        Command::Doctor => {
            let checks = doctor::Doctor::from_env().run();
            for check in &checks {
                writeln!(stdout, "{check}")?;
            }
            if doctor::any_failed(&checks) {
                return Ok(ExitCode::FAILURE);
            }
        }
        Command::Get { json } => {
            let path = kreo_hub_core::default_state_path().context(error::NO_HOME)?;
            let settings = get::load(&path, &mut io::stderr());
            let text = if json {
                format!("{}\n", settings.to_json())
            } else {
                get::render(&settings)
            };
            stdout.write_all(text.as_bytes())?;
        }
        Command::Presets => stdout.write_all(get::presets_table().as_bytes())?,
        Command::Completions { shell } => {
            clap_complete::generate(
                shell.generator(),
                &mut Cli::command(),
                "kreo-hub",
                &mut stdout,
            );
        }
        Command::Lighting { preset } => bus::run(bus::Call::Lighting(preset), &mut stdout)?,
        Command::Music {
            effect,
            gain,
            smoothness,
        } => bus::run(
            bus::Call::Music {
                effect,
                gain,
                smoothness,
            },
            &mut stdout,
        )?,
        Command::Open { section } => bus::run(bus::Call::Open(section), &mut stdout)?,
        Command::Show => bus::run(bus::Call::Show, &mut stdout)?,
        Command::Status => bus::run(bus::Call::Status, &mut stdout)?,
    }
    Ok(ExitCode::SUCCESS)
}
