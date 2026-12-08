//! The whole `bardo-do` program over what the process hands it: the command line, standard input
//! and output, and the bus.
//!
//! Nothing here reads a global; `main` collects those and passes them in.

use crate::SessionBus;
use crate::{Exit, Invocation, NoBus, Report, Stdin, Stdout, exit, needs_bus, run};
use action_client::Intents;

/// Reads standard input to its end. Called only when the command line names `-`.
pub type ReadStdin = fn() -> Stdin;

/// What the process hands the program.
#[derive(Debug, Clone)]
pub struct Process {
    /// The command line, without the program name.
    pub words: Vec<String>,
    /// What standard output is.
    pub stdout: Stdout,
    /// How to read standard input.
    pub stdin: ReadStdin,
}

/// Runs the program on what `process` hands it, and says what it prints and how it ends.
pub async fn execute(process: Process, buses: SessionBus) -> Report {
    let stdin = if process.words.iter().any(|w| w == "-") {
        (process.stdin)()
    } else {
        Stdin::Closed
    };
    let bus = needs_bus(&process.words);
    let invocation = Invocation {
        words: process.words,
        stdin,
        stdout: process.stdout,
    };
    if !bus {
        return run(&Intents::over(NoBus), invocation).await;
    }
    match buses.intents().await {
        Ok(intents) => run(&intents, invocation).await,
        Err(why) => {
            let failure = exit::of_client(&why.into());
            Report {
                stdout: String::new(),
                stderr: format!("bardo-do: {}\n", failure.what),
                exit: failure.exit,
            }
        }
    }
}

/// What a run that panicked is reported as: a terminal should read "unavailable", not a
/// backtrace.
#[must_use]
pub fn broken(why: &str) -> Report {
    Report {
        stdout: String::new(),
        stderr: format!("bardo-do: unavailable: {why}\n"),
        exit: Exit::Unavailable,
    }
}
