//! The labels the router computes itself.
//!
//! An agent never vouches for what it passes: what a caller supplies earns the label its voice
//! earns, and an external agent's words stop being trusted once it has been served something
//! untrusted.

use crate::session::SessionEvent;
use crate::state::SessionRecord;
use account_core::AppName;
use action_core::ArgFault;
use action_manifest::{ActionDecl, ArgSink};
use action_vocab::{Args, ParamName, TargetValue, Value};
use permission_core::{ArgLabels, SessionSaw, SinkIntegrity};
use provenance::{ClientName, Confidentiality, Integrity, Label, Labelled, Source};
use std::collections::BTreeSet;

/// Who is speaking, which sets how much of the labels it supplies the router believes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Voice {
    /// The person, through the launcher or a prompt field: its labels are the surface's.
    Person,
    /// An app calling its own actions: its labels are its own.
    App,
    /// An external client: everything it sends is untrusted.
    External(ClientName),
    /// A terminal (`bardo-do`): the person or an agent typing in it; everything is untrusted.
    Cli,
    /// An external coding agent, through the host that launched it: what it sends is trusted
    /// until the first untrusted thing it was served or reported (the session's taint). The name
    /// is the host's, never the agent's.
    Agent(ClientName),
}

fn label(integrity: Integrity, source: Source) -> Label {
    Label {
        integrity,
        confidentiality: Confidentiality::Public,
        classes: BTreeSet::new(),
        sources: BTreeSet::from([source]),
    }
}

/// The person's own words.
#[must_use]
pub fn user_label() -> Label {
    Label::trusted_user()
}

/// The name of a file in a workspace: written by an agent or by the person, so third-party text.
#[must_use]
pub fn path_label() -> Label {
    label(Integrity::Untrusted, Source::File)
}

/// What an app authored about its own things.
#[must_use]
pub fn app_label(app: &AppName) -> Label {
    label(Integrity::Trusted, Source::App(app.clone()))
}

fn private(c: &Confidentiality) -> bool {
    !matches!(c, Confidentiality::Public)
}

/// The labels in `labels`, equal ones once, joined: `None` for none. A single label needs no
/// join.
pub fn fold_labels(labels: impl IntoIterator<Item = Label>) -> Option<Label> {
    let mut distinct: Vec<Label> = Vec::new();
    for l in labels {
        if !distinct.contains(&l) {
            distinct.push(l);
        }
    }
    distinct.into_iter().reduce(|a, b| a.join(&b))
}

/// Labels every argument: a plain value gets the label its speaker's voice earns.
///
/// # Errors
///
/// Returns the parameter name and the [`ArgFault`] of the first argument that cannot be labelled:
/// a handle, which no caller holds.
pub fn label_args(
    session: &SessionRecord,
    voice: &Voice,
    args: Args,
) -> Result<Args, (ParamName, ArgFault)> {
    args.into_iter()
        .map(
            |(name, arg)| match relabel(session, voice, arg.value, arg.label) {
                Ok(done) => Ok((name, done)),
                Err(fault) => Err((name, fault)),
            },
        )
        .collect()
}

/// The target, unless it names handles, which no caller holds.
///
/// # Errors
///
/// Returns [`ArgFault::WrongType`] when the target is a list of handles.
pub fn plain_target(target: TargetValue) -> Result<TargetValue, ArgFault> {
    match target {
        TargetValue::Handles(_) => Err(ArgFault::WrongType),
        other => Ok(other),
    }
}

fn relabel(
    session: &SessionRecord,
    voice: &Voice,
    value: Value,
    given: Label,
) -> Result<Labelled<Value>, ArgFault> {
    match value {
        Value::Handle(_) => Err(ArgFault::WrongType),
        Value::List(items) => {
            let parts = items
                .into_iter()
                .map(|v| relabel(session, voice, v, given.clone()))
                .collect::<Result<Vec<_>, _>>()?;
            let (values, label) = split(parts, || claim(session, voice, given));
            Ok(Labelled {
                value: Value::List(values),
                label,
            })
        }
        Value::Record(fields) => {
            let (names, parts): (Vec<_>, Vec<_>) = fields
                .into_iter()
                .map(|(k, v)| relabel(session, voice, v, given.clone()).map(|l| (k, l)))
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .unzip();
            let (values, label) = split(parts, || claim(session, voice, given));
            Ok(Labelled {
                value: Value::Record(names.into_iter().zip(values).collect()),
                label,
            })
        }
        plain => {
            let label = claim(session, voice, given);
            Ok(Labelled {
                value: plain,
                label,
            })
        }
    }
}

fn split(parts: Vec<Labelled<Value>>, empty: impl FnOnce() -> Label) -> (Vec<Value>, Label) {
    let label = fold_labels(parts.iter().map(|p| p.label.clone())).unwrap_or_else(empty);
    (parts.into_iter().map(|p| p.value).collect(), label)
}

/// The label a plain value earns from its speaker.
fn claim(session: &SessionRecord, voice: &Voice, given: Label) -> Label {
    match voice {
        Voice::Person | Voice::App => given,
        Voice::External(client) => label(Integrity::Untrusted, Source::Mcp(client.clone())),
        Voice::Cli => label(Integrity::Untrusted, Source::Cli),
        Voice::Agent(client) => label(agent_integrity(&session.saw), Source::Mcp(client.clone())),
    }
}

/// The integrity of what each sink receives: the least trusted argument that feeds it. A sink
/// no argument feeds receives nothing untrusted.
#[must_use]
pub fn sink_integrity(decl: &ActionDecl, args: &Args) -> SinkIntegrity {
    let of = |wanted: &[ArgSink]| {
        let untrusted = decl
            .params
            .iter()
            .filter(|p| wanted.contains(&p.sink))
            .filter_map(|p| args.get(&p.name))
            .any(|a| a.label.integrity == Integrity::Untrusted);
        if untrusted {
            Integrity::Untrusted
        } else {
            Integrity::Trusted
        }
    };
    SinkIntegrity {
        recipient: of(&[ArgSink::Recipient]),
        destination: of(&[ArgSink::Destination, ArgSink::Query]),
        body: of(&[ArgSink::Body]),
        path: of(&[ArgSink::Path]),
    }
}

/// What the router knows about the arguments of one call.
#[must_use]
pub fn arg_labels(args: &Args, session: &SessionRecord) -> ArgLabels {
    ArgLabels {
        per_arg: args
            .iter()
            .map(|(k, v)| (k.clone(), v.label.clone()))
            .collect(),
        planner: agent_integrity(&session.saw),
        saw: session.saw,
    }
}

/// An agent that has seen untrusted content is untrusted.
#[must_use]
pub fn agent_integrity(saw: &SessionSaw) -> Integrity {
    if saw.untrusted {
        Integrity::Untrusted
    } else {
        Integrity::Trusted
    }
}

/// The confidentiality of everything a call carries.
#[must_use]
pub fn args_confidentiality(args: &Args) -> Confidentiality {
    args.values()
        .map(|a| a.label.confidentiality.clone())
        .fold(Confidentiality::Public, |a, b| a.join(&b))
}

/// Takes `label` into the session: what it now has seen can only grow, and a plain untrusted
/// reveal taints it for good.
pub fn absorb(session: &mut SessionRecord, label: &Label) {
    if label.integrity == Integrity::Untrusted {
        session.saw.untrusted = true;
        session.apply(SessionEvent::UntrustedReveal);
    }
    if private(&label.confidentiality) {
        session.saw.private = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use action_vocab::Handle;
    use provenance::{Actor, SpaceId};

    fn record() -> SessionRecord {
        SessionRecord::new(
            Actor::Cli,
            AppName::parse("org.bardo.Mail").expect("app"),
            SpaceId::desktop(),
        )
    }

    fn args_of(value: Value) -> Args {
        let mut args = Args::new();
        args.insert(
            ParamName::parse("body").expect("param"),
            Labelled {
                value,
                label: user_label(),
            },
        );
        args
    }

    #[test]
    fn a_terminal_and_a_client_label_what_they_send_untrusted() {
        let record = record();
        let client = ClientName::parse("claude").expect("client");
        for voice in [Voice::Cli, Voice::External(client)] {
            let labelled = label_args(&record, &voice, args_of(Value::Text("hi".into())))
                .unwrap_or_else(|(name, fault)| panic!("{name:?}: {fault:?}"));
            assert!(
                labelled
                    .values()
                    .all(|a| a.label.integrity == Integrity::Untrusted)
            );
        }
    }

    #[test]
    fn an_agent_is_trusted_until_it_has_read_something_untrusted() {
        let mut record = record();
        let voice = Voice::Agent(ClientName::parse("acp:claude-code").expect("client"));
        let text = || args_of(Value::Text("hi".into()));
        let before = label_args(&record, &voice, text()).expect("labelled");
        assert!(
            before
                .values()
                .all(|a| a.label.integrity == Integrity::Trusted)
        );
        absorb(
            &mut record,
            &Label::untrusted(
                Source::Mail,
                provenance::DataClass::Mail,
                SpaceId::desktop(),
            ),
        );
        let after = label_args(&record, &voice, text()).expect("labelled");
        assert!(
            after
                .values()
                .all(|a| a.label.integrity == Integrity::Untrusted)
        );
    }

    #[test]
    fn a_handle_is_no_value_and_no_target() {
        let record = record();
        let fault = label_args(&record, &Voice::Person, args_of(Value::Handle(Handle(1))));
        assert!(matches!(fault, Err((_, ArgFault::WrongType))));
        assert_eq!(
            plain_target(TargetValue::Handles(vec![Handle(1)])),
            Err(ArgFault::WrongType)
        );
    }
}
