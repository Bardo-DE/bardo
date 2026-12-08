//! The assistant service's one transition: the machines that decide where a summon goes, and the
//! bookkeeping of the conversation, the agents and the lookup of things.

use action_core::Hit;
use base_machine::machine::{Elapsed, Machine};
use base_machine::time::stamp::Stamp;
use shell_launcher::Generation;

use super::command::{AssistantEvent, ConversationEvent};
use super::conversation::Conversation;
use super::model::{Assistant, Lookup, LookupPhase};
use super::summon::{SummonIn, SummonOut};
use super::tap::{TapIn, TapOut, TapParams};

/// `state` after `event` at `at`, and what the daemon must do with the launcher.
#[must_use]
pub fn step(
    state: Assistant,
    event: AssistantEvent,
    at: Stamp,
    tap: &TapParams,
) -> (Assistant, Vec<SummonOut>) {
    match event {
        AssistantEvent::Reached(reached) => (Assistant { reached, ..state }, Vec::new()),
        AssistantEvent::Tapped(facts) => {
            let (tap, taps) = state.tap.step(TapIn::Tap, at, tap, &());
            let state = Assistant { tap, ..state };
            match taps.as_slice() {
                [TapOut::Summon] => summoned(state, SummonIn::Summon(facts), at),
                _ => (state, Vec::new()),
            }
        }
        AssistantEvent::Summoned(facts) => summoned(state, SummonIn::Summon(facts), at),
        AssistantEvent::Elapsed => {
            let (tap, _) = state.tap.step(TapIn::from(Elapsed), at, tap, &());
            (Assistant { tap, ..state }, Vec::new())
        }
        AssistantEvent::LauncherClosed => summoned(state, SummonIn::LauncherClosed, at),
        AssistantEvent::Dismissed => summoned(state, SummonIn::Dismiss, at),
        other => (bookkeeping(state, other), Vec::new()),
    }
}

/// When the tap machine next wants to be stepped with no input.
#[must_use]
pub fn wake(state: &Assistant) -> Option<Stamp> {
    state.tap.wake()
}

/// Step the summon machine.
fn summoned(state: Assistant, input: SummonIn, at: Stamp) -> (Assistant, Vec<SummonOut>) {
    let (summon, outs) = state.summon.clone().step(input, at, &(), &());
    (Assistant { summon, ..state }, outs)
}

/// The events that only change what is published.
fn bookkeeping(state: Assistant, event: AssistantEvent) -> Assistant {
    match event {
        AssistantEvent::Openers(openers) => Assistant { openers, ..state },
        AssistantEvent::ThingsAsked(generation) => Assistant {
            things: state.things.asked(generation),
            ..state
        },
        AssistantEvent::ThingsFound(generation, hits) => Assistant {
            things: state.things.answered(generation, hits),
            ..state
        },
        AssistantEvent::ThingsLate(generation, hits) => Assistant {
            things: state.things.extended(generation, hits, same_thing),
            ..state
        },
        AssistantEvent::ThingsFailed(generation) => Assistant {
            things: state.things.failed(generation),
            ..state
        },
        AssistantEvent::Agents(agents) => Assistant { agents, ..state },
        AssistantEvent::Conversation(event) => Assistant {
            conversation: conversed(state.conversation, event),
            ..state
        },
        // The machines' events are handled by `step`.
        AssistantEvent::Reached(_)
        | AssistantEvent::Tapped(_)
        | AssistantEvent::Summoned(_)
        | AssistantEvent::Elapsed
        | AssistantEvent::LauncherClosed
        | AssistantEvent::Dismissed => state,
    }
}

fn conversed(conversation: Conversation, event: ConversationEvent) -> Conversation {
    match event {
        ConversationEvent::Opening(agent) => Conversation::opening(agent),
        ConversationEvent::Opened => conversation.ready(),
        ConversationEvent::Prompted(text) => conversation.prompted(text),
        ConversationEvent::Update(change) => conversation.changed(change),
        ConversationEvent::Asked(ask) => conversation.asked(ask),
        ConversationEvent::Answered => conversation.answered(),
        ConversationEvent::TurnEnded(notice) => conversation.turn_ended(notice),
        ConversationEvent::Closed(notice) => conversation.closed(notice),
    }
}

fn same_thing(a: &Hit, b: &Hit) -> bool {
    a.entity.id == b.entity.id
}

impl<T: Clone> Lookup<T> {
    /// A newer ask replaces the lookup; an older one is ignored.
    #[must_use]
    pub fn asked(self, generation: Generation) -> Lookup<T> {
        if generation >= self.generation {
            Lookup {
                generation,
                phase: LookupPhase::Asked,
                found: Vec::new(),
            }
        } else {
            self
        }
    }

    /// The answer of the ask in flight.
    #[must_use]
    pub fn answered(self, generation: Generation, found: Vec<T>) -> Lookup<T> {
        if generation == self.generation {
            Lookup {
                phase: LookupPhase::Answered,
                found,
                ..self
            }
        } else {
            self
        }
    }

    /// More found for the ask in flight, those `same` as one already found left out.
    #[must_use]
    pub fn extended(
        self,
        generation: Generation,
        more: Vec<T>,
        same: impl Fn(&T, &T) -> bool,
    ) -> Lookup<T> {
        if generation != self.generation {
            return self;
        }
        let fresh: Vec<T> = more
            .into_iter()
            .filter(|new| !self.found.iter().any(|old| same(old, new)))
            .collect();
        Lookup {
            found: self.found.into_iter().chain(fresh).collect(),
            phase: LookupPhase::Answered,
            ..self
        }
    }

    /// The ask in flight failed.
    #[must_use]
    pub fn failed(self, generation: Generation) -> Lookup<T> {
        if generation == self.generation {
            Lookup {
                phase: LookupPhase::Failed,
                ..self
            }
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use shell_launcher::{LauncherMode, WindowKey};

    use super::*;
    use crate::assistant::conversation::{Change, Phase};
    use crate::assistant::summon::FocusFacts;

    fn facts(launcher: Option<LauncherMode>) -> FocusFacts {
        FocusFacts {
            window: Some(WindowKey(1)),
            launcher,
        }
    }

    fn run(state: Assistant, event: AssistantEvent, at: u64) -> (Assistant, Vec<SummonOut>) {
        step(state, event, Stamp(at), &TapParams::default())
    }

    #[test]
    fn two_taps_inside_the_window_open_the_launcher_as_the_prompt() {
        let (state, out) = run(
            Assistant::default(),
            AssistantEvent::Tapped(facts(None)),
            1000,
        );
        assert!(out.is_empty());
        assert_eq!(wake(&state), Some(Stamp(1350)));
        let (state, out) = run(state, AssistantEvent::Tapped(facts(None)), 1200);
        assert_eq!(
            out,
            vec![SummonOut::OpenLauncher {
                mode: LauncherMode::Assistant,
                window: Some(WindowKey(1)),
            }]
        );
        assert_eq!(wake(&state), None);
    }

    #[test]
    fn a_lone_tap_is_forgotten_when_the_window_passes() {
        let (state, _) = run(
            Assistant::default(),
            AssistantEvent::Tapped(facts(None)),
            1000,
        );
        let (state, out) = run(state, AssistantEvent::Elapsed, 1350);
        assert!(out.is_empty());
        assert_eq!(wake(&state), None);
    }

    #[test]
    fn the_conversation_follows_its_events() {
        let mut state = Assistant::default();
        for event in [
            ConversationEvent::Opening("claude".to_owned()),
            ConversationEvent::Opened,
            ConversationEvent::Prompted("hello".to_owned()),
            ConversationEvent::Update(Change::Said("Hi".to_owned())),
            ConversationEvent::TurnEnded(None),
        ] {
            state = run(state, AssistantEvent::Conversation(event), 0).0;
        }
        assert_eq!(state.conversation.phase, Phase::Ready);
        assert_eq!(state.conversation.entries.len(), 2);
    }

    #[test]
    fn a_later_lookup_replaces_an_earlier_and_an_earlier_answer_is_ignored() {
        let lookup = Lookup::<u8>::default()
            .asked(Generation(2))
            .answered(Generation(1), vec![9])
            .answered(Generation(2), vec![1]);
        assert_eq!(lookup.found, vec![1]);
        assert_eq!(lookup.phase, LookupPhase::Answered);
        let newer = lookup.asked(Generation(3));
        assert_eq!(newer.phase, LookupPhase::Asked);
        assert!(newer.found.is_empty());
    }
}
