//! The service's effects: the session bus, as the shell.

mod acp;
mod intents;
mod msg;
mod run;

pub(crate) use run::{Reach, run};
