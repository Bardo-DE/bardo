//! Why an agent could not be started or used, and where its start went wrong.
//!
//! `AgentError::Unavailable` is one fault for many causes (a folder the sandbox may not write, a
//! process that did not start, an agent that answered nonsense); the person is told one sentence,
//! so the cause is written to the log at the step where it is dropped, and [`Step`] names that
//! step.

use std::fmt;

/// One thing the person can choose: its id as it is written in `agents.toml`, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The id, as `agents.toml` writes it.
    pub id: String,
    /// What the agent calls it, in words a person reads.
    pub name: String,
}

/// The things on offer, for a refusal that asks the person to pick one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choices(pub Vec<Choice>);

impl fmt::Display for Choices {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let line: Vec<String> = self
            .0
            .iter()
            .map(|c| format!("{} ({})", c.name, c.id))
            .collect();
        f.write_str(&line.join(", "))
    }
}

/// Why an agent could not do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AgentError {
    /// Not started, or already closed.
    #[error("the agent is not running a session")]
    NotRunning,
    /// A turn is still being answered.
    #[error("a turn is already in progress")]
    Busy,
    /// The process did not answer.
    #[error("the agent is unavailable")]
    Unavailable,
    /// The agent is not signed in, or refused the sign-in it was given.
    #[error("the agent needs signing in")]
    SignInNeeded,
    /// The configured way of signing in is not one the agent offers.
    #[error("the agent does not offer the configured way of signing in")]
    SignInUnsupported,
    /// The agent needs signing in and `agents.toml` names no way: these are the ways it offers.
    #[error("the agent needs signing in; choose one of: {0}")]
    SignInChoose(Choices),
    /// The configured model is not one the agent offers: these are.
    #[error("that model is not offered; choose one of: {0}")]
    ModelNotOffered(Choices),
    /// The agent offers no way of choosing a model, and one is configured.
    #[error("the agent does not let a model be chosen")]
    ModelNotChoosable,
    /// The agent refused the model that was chosen.
    #[error("the agent did not switch to the chosen model")]
    ModelRefused,
    /// No permission request by that number is waiting for an answer.
    #[error("no such permission request")]
    NoSuchRequest,
    /// The option is not one the permission request offered.
    #[error("the permission request did not offer that option")]
    OptionNotOffered,
}

/// The step of starting an agent that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The folder the agent works in was refused.
    Folder,
    /// The agent process did not start.
    Spawn,
    /// The folder could not be resolved to the real one.
    Resolve,
    /// A message could not be sent to the agent.
    Write,
    /// The agent closed its output or answered with an error.
    Reply,
    /// The agent's answer to `initialize` was not usable.
    Initialize,
    /// The agent's answer to `session/new` was not usable.
    NewSession,
    /// The agent did not finish the handshake in time.
    Timeout,
}

impl Step {
    /// The step as a clause of the log line.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Step::Folder => "the working folder was refused",
            Step::Spawn => "the agent did not start",
            Step::Resolve => "the working folder could not be resolved",
            Step::Write => "the agent could not be written to",
            Step::Reply => "the agent closed or refused",
            Step::Initialize => "the agent's start-up answer was not usable",
            Step::NewSession => "the agent's new-session answer was not usable",
            Step::Timeout => "the agent did not answer in time",
        }
    }

    /// The log line for this step failing because of `cause`.
    pub fn told(self, cause: &dyn fmt::Display) -> String {
        format!("{}: {cause}", self.words())
    }

    /// `Unavailable`, with the step and its cause written to the log.
    pub fn unavailable(self, cause: &dyn fmt::Display) -> AgentError {
        tracing::warn!("{}", self.told(cause));
        AgentError::Unavailable
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_start_keeps_its_step_and_its_cause() {
        let cause = "the network forwarder did not start";
        let told = Step::Spawn.told(&cause);
        assert!(told.contains("the agent did not start"), "{told}");
        assert!(told.contains("network forwarder"), "{told}");
        let other = Step::Spawn.told(&"the sandbox did not start");
        assert_ne!(told, other);
        assert_eq!(Step::Spawn.unavailable(&cause), AgentError::Unavailable);
    }

    #[test]
    fn every_step_has_its_own_words() {
        let steps = [
            Step::Folder,
            Step::Spawn,
            Step::Resolve,
            Step::Write,
            Step::Reply,
            Step::Initialize,
            Step::NewSession,
            Step::Timeout,
        ];
        let words: std::collections::BTreeSet<_> = steps.iter().map(|s| s.words()).collect();
        assert_eq!(words.len(), steps.len());
    }
}
