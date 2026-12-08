//! The panel's assistant mode: the field is a prompt, the rows are the assistant's (what to send,
//! its question, its plan and the conversation, newest first) and the selected row's whole words
//! are the pane.
//!
//! The mode is the opening's (`LauncherOpening::mode`): the summon opens it, the double tap
//! switches it in place. These are the handlers that belong to it: the keys it reads before the
//! palette does, the switch of mode in place, and the search that follows the conversation.

use dioxus::prelude::*;
use shell_launcher::LauncherMode;
use shell_model::assistant::{AssistantCommand, Summon};
use shell_ui_kit::links::LauncherOpening;

use crate::launcher::events::PanelCtx;
use crate::launcher::keymap::{AssistantKey, assistant_key};
use crate::launcher::keys::LauncherState;
use crate::launcher::session::{Session, filter_for};

impl PanelCtx {
    /// Whether the opening on this output is in assistant mode.
    pub(crate) fn in_assistant_mode(&self) -> bool {
        self.opening()
            .is_some_and(|opening| opening.mode == LauncherMode::Assistant)
    }

    /// Tell the assistant service something.
    pub(crate) fn assistant_send(&self, command: AssistantCommand) {
        if let Err(error) = self.services.assistant.control.send(command) {
            eprintln!("bardo-shell: launcher: {error}");
        }
    }

    /// The panel's mode changed in place (the same opening): becoming a prompt keeps the search
    /// text aside and empties the field; going back puts it back. The rows follow the mode.
    pub(crate) fn mode_changed(&self, opening: &LauncherOpening) {
        let Some(session) = self.current() else {
            return;
        };
        let keys = |keys: LauncherState| LauncherState {
            filter: filter_for(opening.mode, opening.scope),
            selected: 0,
            ..keys
        };
        let next = match opening.mode {
            LauncherMode::Assistant => Session {
                kept: Some(session.query.clone()),
                query: String::new(),
                keys: keys(session.keys),
                ..session
            },
            LauncherMode::Search => Session {
                query: session.kept.clone().unwrap_or_default(),
                kept: None,
                keys: keys(session.keys),
                ..session
            },
        };
        let (query, filter) = (next.query.clone(), next.keys.filter);
        let mut store = self.session;
        store.set(next);
        self.search(&query, filter);
        self.field.request();
        if opening.mode == LauncherMode::Assistant {
            self.assistant_send(AssistantCommand::Open);
        }
    }

    /// A key before the palette reads it, in assistant mode: Escape puts the assistant away,
    /// Command-period stops the agent. `false` when it is not one of those or the mode is not the
    /// assistant's.
    pub(crate) fn assistant_claim(
        &self,
        key: &Key,
        modifiers: Modifiers,
        action: Option<&keymap::Action>,
    ) -> bool {
        if !self.in_assistant_mode() {
            return false;
        }
        match assistant_key(key, modifiers, action) {
            Some(AssistantKey::Escape) => {
                // The summon decides whether Escape closes the panel or restores the search it
                // came from; a panel nobody summoned has no summon to ask.
                let summoned = matches!(
                    self.services.assistant.state.borrow().summon,
                    Summon::InLauncher { .. }
                );
                if summoned {
                    self.assistant_send(AssistantCommand::Dismiss);
                } else {
                    self.link.close();
                }
                true
            }
            Some(AssistantKey::Stop) => {
                self.assistant_send(AssistantCommand::Stop);
                true
            }
            None => false,
        }
    }

    /// The conversation moved (an update arrived, a question was asked): ask again for the rows it
    /// makes, in assistant mode.
    pub(crate) fn assistant_refresh(&self) {
        if !self.in_assistant_mode() {
            return;
        }
        if let Some(session) = self.current() {
            self.search(&session.query, session.keys.filter);
        }
    }
}
