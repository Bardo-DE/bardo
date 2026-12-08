//! The need for an account that runs an agent program.

use crate::short::{Shortfall, Wants, first_short};
use account_capability::{AgentCap, AgentProgram};
use serde::{Deserialize, Serialize};

/// "Which account runs this agent": the program.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AgentNeed {
    /// The program asked for; an account offers only the programs its provider file names.
    pub program: AgentProgram,
}

impl AgentNeed {
    /// An account that runs `program`.
    #[must_use]
    pub fn new(program: AgentProgram) -> Self {
        Self { program }
    }
}

impl Wants<AgentCap> for AgentNeed {
    fn short_of(&self, offer: &AgentCap) -> Option<Shortfall> {
        first_short(&[(self.program == offer.program, Shortfall::Program)])
    }
}
