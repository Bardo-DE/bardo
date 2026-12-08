//! The assistant's rows: what to send, the question the agent waits on, its plan and the
//! conversation so far, newest first.
//!
//! The rows show only when the filter is the assistant's own (`Scope::Only`), which is what the
//! panel's assistant mode asks; a search among apps and files has no such rows. A row's title is
//! the first line of what was said, and the whole of it is the row's [`Subject::Said`], which the
//! pane shows. Whatever the agent wrote is drawn as text, never read as markup.

use shell_launcher::{
    Activation, AssistantAct, Choice, IconRef, Item, ItemId, Provider, ProviderKind, Query,
    ResultSink, Scope, Score, Subject,
};
use shell_model::assistant::{
    Assistant, Entry, Permission, Phase, PlanItem, PlanStatus, ToolCall, ToolStatus,
};
use shell_model::untrusted::clip_chars;
use tokio::sync::watch;

/// The id prefix of the row that sends: the prompt follows it.
const SEND: &str = "send:";

/// The id of the row that stops the agent.
const STOP: &str = "stop";

/// The id prefix of an option of the agent's question: the request and the option follow it,
/// each cut at the last colon.
const ANSWER: &str = "answer:";

/// The longest title a row of the conversation takes.
const TITLE_CHARS: usize = 120;

/// Rows from the assistant's state.
#[derive(Debug, Clone)]
pub struct AssistantProvider {
    /// The assistant service's state.
    pub assistant: watch::Receiver<Assistant>,
}

impl Provider for AssistantProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Assistant
    }

    fn query(&self, query: &Query, sink: &mut dyn ResultSink) {
        if query.is_cancelled() {
            return;
        }
        let state = self.assistant.borrow().clone();
        let items = if query.scope == Scope::Only(ProviderKind::Assistant) && state.reached {
            rows(&state, query.text.trim())
        } else {
            Vec::new()
        };
        sink.push(items);
    }

    fn activate(&self, item: &Item, choice: &Choice) -> Activation {
        if *choice != Choice::Primary {
            return Activation::Nothing;
        }
        let id = item.id.0.as_str();
        if id == STOP {
            return Activation::Assistant(AssistantAct::Stop);
        }
        if let Some(prompt) = id.strip_prefix(SEND) {
            return Activation::Assistant(AssistantAct::Send {
                prompt: prompt.to_owned(),
            });
        }
        match id
            .strip_prefix(ANSWER)
            .and_then(|rest| rest.rsplit_once(':'))
        {
            Some((request, option)) => Activation::Assistant(AssistantAct::Answer {
                request: request.to_owned(),
                option: option.to_owned(),
            }),
            None => Activation::Nothing,
        }
    }
}

/// The rows for `text`: the question the agent waits on, else Stop while it works, else Send for
/// what is typed; then the plan; then the conversation, newest first.
fn rows(state: &Assistant, text: &str) -> Vec<Item> {
    let conversation = &state.conversation;
    let mut rows = Vec::new();
    let mut place = 1000_u32;
    let mut next = || {
        place = place.saturating_sub(1);
        Score(place)
    };
    if let Some(ask) = &conversation.ask {
        rows.extend(answer_rows(ask, &mut next));
    } else if conversation.phase == Phase::Working {
        rows.push(row(
            STOP.to_owned(),
            "Stop",
            "Stop what the assistant is doing",
            "square",
            next(),
            Subject::None,
        ));
    } else if !text.is_empty() && conversation.phase != Phase::Opening {
        rows.push(row(
            format!("{SEND}{text}"),
            &format!("Ask {}", agent_name(state)),
            text,
            "sparkles",
            next(),
            Subject::None,
        ));
    }
    if conversation.phase == Phase::Opening {
        rows.push(row(
            "opening".to_owned(),
            &format!("Starting {}", agent_name(state)),
            "",
            "clock",
            next(),
            Subject::None,
        ));
    }
    if let Some(notice) = &conversation.notice {
        rows.push(row(
            "notice".to_owned(),
            notice,
            "",
            "sparkles",
            next(),
            Subject::None,
        ));
    }
    for (at, item) in conversation.plan.iter().enumerate() {
        rows.push(plan_row(item, at, next()));
    }
    for (at, entry) in conversation.entries.iter().enumerate().rev() {
        rows.push(entry_row(entry, at, next()));
    }
    rows
}

/// The name of the agent the person talks to: the one the session is with, else the first
/// installed, else "the assistant".
fn agent_name(state: &Assistant) -> String {
    let id = state.conversation.agent.as_ref();
    state
        .agents
        .iter()
        .find(|agent| Some(&agent.id) == id)
        .or_else(|| state.agents.first())
        .map_or_else(|| "the assistant".to_owned(), |agent| agent.name.clone())
}

fn answer_rows<'a>(
    ask: &'a Permission,
    next: &'a mut impl FnMut() -> Score,
) -> impl Iterator<Item = Item> + 'a {
    ask.options.iter().map(move |option| {
        row(
            format!("{ANSWER}{}:{}", ask.request, option.id),
            &option.label,
            &clip_chars(&ask.title, TITLE_CHARS),
            if option.allows { "check" } else { "x" },
            next(),
            Subject::None,
        )
    })
}

fn plan_row(item: &PlanItem, at: usize, score: Score) -> Item {
    let glyph = match item.status {
        PlanStatus::Done => "check",
        PlanStatus::Running => "play",
        PlanStatus::Pending => "circle",
    };
    row(
        format!("plan:{at}"),
        &clip_chars(&item.text, TITLE_CHARS),
        "",
        glyph,
        score,
        Subject::None,
    )
}

fn entry_row(entry: &Entry, at: usize, score: Score) -> Item {
    let id = format!("entry:{at}");
    match entry {
        Entry::You(text) => said(id, text, "You", "send", score),
        Entry::Agent(text) => said(id, text, "", "sparkles", score),
        Entry::Thought(text) => {
            let mut item = said(id, text, "", "clock", score);
            item.subtitle = std::mem::replace(&mut item.title, "Thinking".to_owned());
            item
        }
        Entry::Tool(call) => tool_row(id, call, score),
    }
}

/// A row for words, whose whole is the pane's.
fn said(id: String, text: &str, subtitle: &str, glyph: &str, score: Score) -> Item {
    let first = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    row(
        id,
        &clip_chars(first.trim(), TITLE_CHARS),
        subtitle,
        glyph,
        score,
        Subject::Said(shell_launcher::Excerpt(text.to_owned())),
    )
}

fn tool_row(id: String, call: &ToolCall, score: Score) -> Item {
    let (glyph, status) = match call.status {
        ToolStatus::Pending => ("circle", "Waiting"),
        ToolStatus::Running => ("play", "Working"),
        ToolStatus::Done => ("check", "Done"),
        ToolStatus::Failed => ("x", "Failed"),
    };
    row(
        id,
        &clip_chars(&call.title, TITLE_CHARS),
        status,
        glyph,
        score,
        Subject::None,
    )
}

fn row(
    id: String,
    title: &str,
    subtitle: &str,
    glyph: &str,
    score: Score,
    subject: Subject,
) -> Item {
    Item {
        id: ItemId(id),
        provider: ProviderKind::Assistant,
        title: title.to_owned(),
        subtitle: subtitle.to_owned(),
        icon: IconRef::Glyph(glyph.to_owned()),
        score,
        actions: Vec::new(),
        subject,
    }
}

#[cfg(test)]
mod tests {
    use shell_launcher::{Cancel, VecSink};
    use shell_model::assistant::{Agent, Change, Conversation, PermissionOption};

    use super::*;

    fn provider(state: Assistant) -> AssistantProvider {
        let (_, assistant) = watch::channel(state);
        AssistantProvider { assistant }
    }

    fn state(conversation: Conversation) -> Assistant {
        Assistant {
            reached: true,
            agents: vec![Agent {
                id: "claude".to_owned(),
                name: "Claude Code".to_owned(),
            }],
            conversation,
            ..Assistant::default()
        }
    }

    fn query(text: &str, scope: Scope) -> Query {
        match scope {
            Scope::Only(kind) => Query::begin_only(text, &Cancel::new(), kind),
            Scope::All => Query::begin(text, &Cancel::new()),
        }
    }

    fn items(provider: &AssistantProvider, text: &str, scope: Scope) -> Vec<Item> {
        let mut sink = VecSink::default();
        provider.query(&query(text, scope), &mut sink);
        sink.0.into_iter().flatten().collect()
    }

    fn titles(provider: &AssistantProvider, text: &str, scope: Scope) -> Vec<String> {
        items(provider, text, scope)
            .into_iter()
            .map(|item| item.title)
            .collect()
    }

    fn ready() -> Conversation {
        Conversation::opening("claude".to_owned()).ready()
    }

    #[test]
    fn nothing_shows_among_the_searches_or_without_the_seat() {
        let found = provider(state(ready()));
        assert!(titles(&found, "hi", Scope::All).is_empty());
        let mut away = state(ready());
        away.reached = false;
        assert!(titles(&provider(away), "hi", Scope::Only(ProviderKind::Assistant)).is_empty());
    }

    #[test]
    fn what_is_typed_is_sent_to_the_named_agent() {
        let found = provider(state(ready()));
        let alone = Scope::Only(ProviderKind::Assistant);
        assert_eq!(titles(&found, "tidy up", alone), vec!["Ask Claude Code"]);
        assert!(titles(&found, "", alone).is_empty());
        let item = items(&found, "tidy up", alone)[0].clone();
        assert_eq!(
            found.activate(&item, &Choice::Primary),
            Activation::Assistant(AssistantAct::Send {
                prompt: "tidy up".to_owned()
            })
        );
    }

    #[test]
    fn while_the_agent_works_the_first_row_stops_it_and_the_conversation_follows_newest_first() {
        let conversation = ready()
            .prompted("tidy up".to_owned())
            .changed(Change::Said("Done.\nAll tidy.".to_owned()));
        let found = provider(state(conversation));
        let alone = Scope::Only(ProviderKind::Assistant);
        assert_eq!(
            titles(&found, "more", alone),
            vec!["Stop", "Done.", "tidy up"]
        );
        let items = items(&found, "", alone);
        assert_eq!(
            found.activate(&items[0], &Choice::Primary),
            Activation::Assistant(AssistantAct::Stop)
        );
        assert_eq!(
            items[1].subject,
            Subject::Said(shell_launcher::Excerpt("Done.\nAll tidy.".to_owned()))
        );
    }

    #[test]
    fn the_agents_question_comes_first_as_its_options() {
        let conversation = ready().prompted("x".to_owned()).asked(Permission {
            request: "r:1".to_owned(),
            title: "Delete the file".to_owned(),
            options: vec![
                PermissionOption {
                    id: "once".to_owned(),
                    label: "Allow".to_owned(),
                    allows: true,
                },
                PermissionOption {
                    id: "no".to_owned(),
                    label: "Reject".to_owned(),
                    allows: false,
                },
            ],
        });
        let found = provider(state(conversation));
        let alone = Scope::Only(ProviderKind::Assistant);
        let items = items(&found, "", alone);
        assert_eq!(items[0].title, "Allow");
        assert_eq!(items[1].title, "Reject");
        assert_eq!(
            found.activate(&items[1], &Choice::Primary),
            Activation::Assistant(AssistantAct::Answer {
                request: "r:1".to_owned(),
                option: "no".to_owned()
            })
        );
    }
}
