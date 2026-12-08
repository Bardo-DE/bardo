//! The `mouse_gestures` command line: the daemon and its probe and schema verbs. `run` is the
//! one way in, and the only place that reads the process environment.

mod probe;
mod schema;

#[cfg(test)]
mod tests;

use crate::daemon::uinput::Origin;
use crate::daemon::{self, Env};
use crate::error::Error;
use mouse_gestures_core::config::{Config, to_toml};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage:
  bardo-mouse-gestures [--direct-uinput]    run the daemon (--direct-uinput: make the virtual devices
                                            without the input service, for development)
  bardo-mouse-gestures --check-uinput [--direct-uinput]
                                            can bardo-mouse-gestures make its virtual devices? (asks for a touchpad
                                            and lets it go)
  bardo-mouse-gestures --print-config       print the default gestures.toml
  bardo-mouse-gestures --write-schema DIR   write mouse-gestures.settings.toml, the schema of gestures.toml,
                                            into DIR (for the Settings app)";

/// One invocation of the command.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    Daemon {
        origin: Origin,
    },
    CheckUinput {
        origin: Origin,
    },
    PrintConfig,
    WriteSchema {
        dir: PathBuf,
    },
    Version,
}

/// The command `args` (without the program name) ask for; `None` is a usage error.
fn parse(args: &[&str]) -> Option<Command> {
    match args {
        [] => Some(Command::Daemon {
            origin: Origin::Service,
        }),
        ["--direct-uinput"] => Some(Command::Daemon {
            origin: Origin::Direct,
        }),
        ["--check-uinput"] => Some(Command::CheckUinput {
            origin: Origin::Service,
        }),
        ["--check-uinput", "--direct-uinput"] => Some(Command::CheckUinput {
            origin: Origin::Direct,
        }),
        ["--print-config"] => Some(Command::PrintConfig),
        ["--write-schema", dir] => Some(Command::WriteSchema {
            dir: PathBuf::from(dir),
        }),
        ["--version"] => Some(Command::Version),
        _ => None,
    }
}

/// Runs the command `args` (the program name first) name, with the process environment.
pub fn run(args: impl IntoIterator<Item = String>) -> ExitCode {
    let args: Vec<String> = args.into_iter().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let env = Env::from_lookup(|k| std::env::var(k).ok());
    let result = match parse(&args) {
        None => Err(Error::Usage(USAGE)),
        Some(command) => execute(command, &env),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bardo-mouse-gestures: {e}");
            ExitCode::FAILURE
        }
    }
}

fn execute(command: Command, env: &Env) -> Result<(), Error> {
    match command {
        Command::Daemon { origin } => daemon::run(env, origin),
        Command::CheckUinput { origin } => probe::check_uinput(origin),
        Command::PrintConfig => {
            print!("{}", to_toml(&Config::default()));
            Ok(())
        }
        Command::WriteSchema { dir } => schema::write_schema(&dir),
        Command::Version => {
            println!("bardo-mouse-gestures {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    }
}
