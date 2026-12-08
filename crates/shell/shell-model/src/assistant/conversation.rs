//! The conversation with the agent, as the panel draws it: what you said, what the agent said,
//! its thoughts, the tool calls it made and how each went, its plan as a checklist, and the
//! question it is waiting on.
//!
//! The service turns each update the agent sends into one [`Change`] and keeps the result here.
//! Every word the agent wrote is data for the screen alone: drawn as text, never read as
//! markup.

/// How far the conversation has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Phase {
    /// No session is open.
    #[default]
    Closed,
    /// The agent is being started and the session opened.
    Opening,
    /// The agent waits for the next prompt.
    Ready,
    /// A prompt is being worked on.
    Working,
}

/// One line of the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// What the person said.
    You(String),
    /// What the agent said.
    Agent(String),
    /// What the agent thought, shown folded.
    Thought(String),
    /// A tool call the agent made.
    Tool(ToolCall),
}

/// A tool call, as its card shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    /// The agent's own id for the call.
    pub id: String,
    /// What the call is, in the agent's words.
    pub title: String,
    /// How it is going.
    pub status: ToolStatus,
}

/// How a tool call is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolStatus {
    /// Not started.
    Pending,
    /// Running.
    Running,
    /// Finished.
    Done,
    /// Failed.
    Failed,
}

/// One step of the agent's plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanItem {
    /// What the step is.
    pub text: String,
    /// How far it is.
    pub status: PlanStatus,
}

/// How far a plan step is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanStatus {
    /// Not started.
    Pending,
    /// Under way.
    Running,
    /// Done.
    Done,
}

/// A question the agent is waiting on: whether it may do something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permission {
    /// The agent's id for the question, which the answer names.
    pub request: String,
    /// What it wants to do, in the agent's words.
    pub title: String,
    /// The answers it offers, in its order.
    pub options: Vec<PermissionOption>,
}

/// One answer to a [`Permission`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionOption {
    /// The agent's id for the option, which the answer names.
    pub id: String,
    /// The button's words.
    pub label: String,
    /// Whether this option lets the agent go ahead.
    pub allows: bool,
}

/// What one update of the agent changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// More of the agent's message.
    Said(String),
    /// More of the agent's thought.
    Thought(String),
    /// A tool call began.
    Tool(ToolCall),
    /// A tool call moved: its new title and status, where the update names them.
    ToolMoved {
        /// The call.
        id: String,
        /// Its new title.
        title: Option<String>,
        /// Its new status.
        status: Option<ToolStatus>,
    },
    /// The agent's plan, whole: each update replaces the last.
    Plan(Vec<PlanItem>),
}

/// The conversation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Conversation {
    /// The agent's id; none while no session is open.
    pub agent: Option<String>,
    /// How far it has got.
    pub phase: Phase,
    /// What was said, oldest first.
    pub entries: Vec<Entry>,
    /// The agent's plan.
    pub plan: Vec<PlanItem>,
    /// The question the agent waits on.
    pub ask: Option<Permission>,
    /// A plain sentence when the agent could not be used or a turn failed.
    pub notice: Option<String>,
}

impl Conversation {
    /// A session with `agent` is being opened: the conversation starts empty.
    #[must_use]
    pub fn opening(agent: String) -> Conversation {
        Conversation {
            agent: Some(agent),
            phase: Phase::Opening,
            ..Conversation::default()
        }
    }

    /// The session is open.
    #[must_use]
    pub fn ready(self) -> Conversation {
        Conversation {
            phase: Phase::Ready,
            ..self
        }
    }

    /// The person sent `text`: it is a line of the conversation and the agent is at work.
    #[must_use]
    pub fn prompted(mut self, text: String) -> Conversation {
        self.entries.push(Entry::You(text));
        self.plan.clear();
        self.notice = None;
        Conversation {
            phase: Phase::Working,
            ..self
        }
    }

    /// The agent's update.
    #[must_use]
    pub fn changed(mut self, change: Change) -> Conversation {
        match change {
            Change::Said(more) => match self.entries.last_mut() {
                Some(Entry::Agent(text)) => text.push_str(&more),
                _ => self.entries.push(Entry::Agent(more)),
            },
            Change::Thought(more) => match self.entries.last_mut() {
                Some(Entry::Thought(text)) => text.push_str(&more),
                _ => self.entries.push(Entry::Thought(more)),
            },
            Change::Tool(call) => {
                let known = self.entries.iter_mut().find_map(|entry| match entry {
                    Entry::Tool(known) if known.id == call.id => Some(known),
                    _ => None,
                });
                match known {
                    Some(known) => *known = call,
                    None => self.entries.push(Entry::Tool(call)),
                }
            }
            Change::ToolMoved { id, title, status } => {
                let known = self.entries.iter_mut().find_map(|entry| match entry {
                    Entry::Tool(known) if known.id == id => Some(known),
                    _ => None,
                });
                if let Some(known) = known {
                    if let Some(title) = title {
                        known.title = title;
                    }
                    if let Some(status) = status {
                        known.status = status;
                    }
                }
            }
            Change::Plan(plan) => self.plan = plan,
        }
        self
    }

    /// The agent asks whether it may go ahead.
    #[must_use]
    pub fn asked(self, ask: Permission) -> Conversation {
        Conversation {
            ask: Some(ask),
            ..self
        }
    }

    /// The question was answered.
    #[must_use]
    pub fn answered(self) -> Conversation {
        Conversation { ask: None, ..self }
    }

    /// The turn is over; `notice` says why when it failed.
    #[must_use]
    pub fn turn_ended(self, notice: Option<String>) -> Conversation {
        Conversation {
            phase: Phase::Ready,
            ask: None,
            notice,
            ..self
        }
    }

    /// The session is gone, or could not be opened: the sentence says why. What was said stays
    /// on screen.
    #[must_use]
    pub fn closed(self, notice: Option<String>) -> Conversation {
        Conversation {
            agent: None,
            phase: Phase::Closed,
            ask: None,
            notice,
            ..self
        }
    }

    /// Whether a prompt can be sent now.
    #[must_use]
    pub fn can_prompt(&self) -> bool {
        self.phase == Phase::Ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> Conversation {
        Conversation::opening("claude".to_owned()).ready()
    }

    fn tool(id: &str, status: ToolStatus) -> ToolCall {
        ToolCall {
            id: id.to_owned(),
            title: format!("call {id}"),
            status,
        }
    }

    #[test]
    fn a_prompt_is_a_line_and_starts_the_work() {
        let c = ready().prompted("tidy the desktop".to_owned());
        assert_eq!(c.entries, vec![Entry::You("tidy the desktop".to_owned())]);
        assert_eq!(c.phase, Phase::Working);
        assert!(!c.can_prompt());
    }

    #[test]
    fn chunks_of_one_kind_join_and_a_change_of_kind_starts_a_line() {
        let c = ready()
            .changed(Change::Said("Hel".to_owned()))
            .changed(Change::Said("lo".to_owned()))
            .changed(Change::Thought("hm".to_owned()))
            .changed(Change::Said("again".to_owned()));
        assert_eq!(
            c.entries,
            vec![
                Entry::Agent("Hello".to_owned()),
                Entry::Thought("hm".to_owned()),
                Entry::Agent("again".to_owned()),
            ]
        );
    }

    #[test]
    fn a_tool_call_moves_in_place() {
        let c = ready()
            .changed(Change::Tool(tool("a", ToolStatus::Running)))
            .changed(Change::Tool(tool("b", ToolStatus::Pending)))
            .changed(Change::ToolMoved {
                id: "a".to_owned(),
                title: None,
                status: Some(ToolStatus::Done),
            })
            .changed(Change::ToolMoved {
                id: "gone".to_owned(),
                title: Some("x".to_owned()),
                status: None,
            });
        assert_eq!(
            c.entries,
            vec![
                Entry::Tool(tool("a", ToolStatus::Done)),
                Entry::Tool(tool("b", ToolStatus::Pending)),
            ]
        );
    }

    #[test]
    fn a_plan_replaces_the_last_and_a_new_prompt_clears_it() {
        let item = |text: &str, status| PlanItem {
            text: text.to_owned(),
            status,
        };
        let c = ready()
            .changed(Change::Plan(vec![item("one", PlanStatus::Pending)]))
            .changed(Change::Plan(vec![item("one", PlanStatus::Done)]));
        assert_eq!(c.plan, vec![item("one", PlanStatus::Done)]);
        assert!(
            c.turn_ended(None)
                .prompted("next".to_owned())
                .plan
                .is_empty()
        );
    }

    #[test]
    fn a_question_waits_until_answered_or_the_turn_ends() {
        let ask = Permission {
            request: "r1".to_owned(),
            title: "Delete".to_owned(),
            options: vec![PermissionOption {
                id: "yes".to_owned(),
                label: "Allow".to_owned(),
                allows: true,
            }],
        };
        let c = ready().prompted("x".to_owned()).asked(ask.clone());
        assert_eq!(c.ask, Some(ask.clone()));
        assert_eq!(c.clone().answered().ask, None);
        let ended = c.turn_ended(Some("Stopped.".to_owned()));
        assert_eq!(ended.ask, None);
        assert_eq!(ended.phase, Phase::Ready);
        assert_eq!(ended.notice.as_deref(), Some("Stopped."));
    }

    #[test]
    fn a_closed_session_keeps_what_was_said() {
        let c = ready()
            .prompted("hi".to_owned())
            .closed(Some("It stopped.".to_owned()));
        assert_eq!(c.phase, Phase::Closed);
        assert_eq!(c.agent, None);
        assert_eq!(c.entries.len(), 1);
        assert!(!c.can_prompt());
    }
}
