//! The Assistant page's choice of agent: the assistants installed on this computer, and which one
//! the person's stored choice names. Pure; the list is the window's to read.

use crate::absence::Absence;
use settings_types::schema::Page;

/// The page's slug: what `--page` and `open-page` take.
pub const ASSISTANT_SLUG: &str = "assistant";

/// The key that holds the id of the assistant the person chose; empty means the first one.
pub const AGENT_KEY: &str = "assistant.agent";

/// The most assistants one list holds: a host that names more is cut short.
pub const AGENTS_MAX: usize = 64;

/// The Assistant page as the catalogue holds it.
#[must_use]
pub fn assistant_page() -> Page {
    Page::declared(ASSISTANT_SLUG)
}

/// One installed assistant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentChoice {
    /// What the choice is stored as.
    pub id: String,
    /// What the person reads.
    pub name: String,
}

/// What the Assistant page knows of the assistants installed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AgentsState {
    /// Not asked yet.
    #[default]
    Looking,
    /// The list could not be read, for this reason.
    Unavailable(Absence),
    /// The assistants installed, in the order the host lists them; maybe none.
    Ready(Vec<AgentChoice>),
}

/// The choices the host listed as `(id, name)`: at most [`AGENTS_MAX`], a row with no id left
/// out, and an id standing in for a missing name.
#[must_use]
pub fn agent_choices_of(rows: Vec<(String, String)>) -> Vec<AgentChoice> {
    rows.into_iter()
        .filter(|(id, _)| !id.is_empty())
        .take(AGENTS_MAX)
        .map(|(id, name)| AgentChoice {
            name: if name.is_empty() { id.clone() } else { name },
            id,
        })
        .collect()
}

/// The assistant the page shows as chosen for the stored `chosen`: the one it names, else the
/// first when nothing is stored (the shell asks the first), else none (the stored one is not
/// installed any more).
#[must_use]
pub fn chosen_agent<'a>(agents: &'a [AgentChoice], chosen: &str) -> Option<&'a AgentChoice> {
    if chosen.is_empty() {
        agents.first()
    } else {
        agents.iter().find(|agent| agent.id == chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::{AGENTS_MAX, AgentChoice, agent_choices_of, chosen_agent};

    fn choice(id: &str, name: &str) -> AgentChoice {
        AgentChoice {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn a_missing_name_is_the_id_and_a_missing_id_is_no_choice() {
        let rows = vec![
            ("claude".to_owned(), "Claude Code".to_owned()),
            ("codex".to_owned(), String::new()),
            (String::new(), "Nobody".to_owned()),
        ];
        assert_eq!(
            agent_choices_of(rows),
            [choice("claude", "Claude Code"), choice("codex", "codex")]
        );
    }

    #[test]
    fn a_long_list_is_cut() {
        let rows = (0..AGENTS_MAX + 5)
            .map(|n| (format!("a{n}"), format!("A {n}")))
            .collect();
        assert_eq!(agent_choices_of(rows).len(), AGENTS_MAX);
    }

    #[test]
    fn nothing_stored_shows_the_first_and_an_unknown_id_shows_none() {
        let agents = [choice("claude", "Claude Code"), choice("codex", "Codex")];
        assert_eq!(chosen_agent(&agents, ""), Some(&agents[0]));
        assert_eq!(chosen_agent(&agents, "codex"), Some(&agents[1]));
        assert_eq!(chosen_agent(&agents, "gone"), None);
        assert_eq!(chosen_agent(&[], ""), None);
    }
}
