//! The service's effects: the session bus, as the shell.

mod acp;
mod intents;
mod run;

pub(crate) use run::{Reach, run};
