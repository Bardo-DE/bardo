//! A DOM key as the panel's [`LauncherKey`] (design/06 §20.2): arrows, Enter, Tab and Shift+Tab,
//! Escape, and the shared action that opens the row's actions (`shell.show-actions`, ⌘K).
//!
//! The keymap resolves a key to an action first (`PanelCtx::resolved`); these read the action,
//! never a modifier that means Command. Pure.

use dioxus::prelude::{Key, Modifiers, NamedKey};
use keymap::{Action, StandardAction};
use shell_launcher::OwnAction;

use crate::launcher::keys::LauncherKey;

/// `key` with `modifiers` held, when the panel handles it; `action` is what the keymap made of
/// the key.
pub fn launcher_key(
    key: &Key,
    modifiers: Modifiers,
    action: Option<&Action>,
) -> Option<LauncherKey> {
    match key {
        Key::Named(NamedKey::ArrowUp) => Some(LauncherKey::Up),
        Key::Named(NamedKey::ArrowDown) => Some(LauncherKey::Down),
        Key::Named(NamedKey::Enter) => Some(LauncherKey::Enter),
        Key::Named(NamedKey::Escape) => Some(LauncherKey::Escape),
        Key::Named(NamedKey::Tab) if modifiers.contains(Modifiers::SHIFT) => {
            Some(LauncherKey::ShiftTab)
        }
        Key::Named(NamedKey::Tab) => Some(LauncherKey::Tab),
        _ => action
            .and_then(OwnAction::of)
            .filter(|own| *own == OwnAction::ShowActions)
            .map(|_| LauncherKey::Actions),
    }
}

/// A key assistant mode reads before the palette does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssistantKey {
    /// Escape: the summon decides whether it closes the panel or restores the search.
    Escape,
    /// Command-period: stop what the agent is doing.
    Stop,
}

/// `key` with `modifiers` held, when it is one assistant mode reads before the palette does:
/// Escape, and the standard action Cancel (⌘.), which stops the agent.
#[must_use]
pub fn assistant_key(
    key: &Key,
    modifiers: Modifiers,
    action: Option<&Action>,
) -> Option<AssistantKey> {
    match (key, action) {
        (Key::Named(NamedKey::Escape), _) if modifiers.is_empty() => Some(AssistantKey::Escape),
        (_, Some(Action::Standard(StandardAction::Cancel))) => Some(AssistantKey::Stop),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{assistant_key, launcher_key};
    use crate::launcher::keys::LauncherKey;
    use dioxus::prelude::{Key, Modifiers, NamedKey};
    use keymap::{Action, StandardAction};
    use shell_launcher::OwnAction;

    type LauncherCase = (Key, Modifiers, Option<Action>, Option<LauncherKey>);

    fn own(action: OwnAction) -> Option<Action> {
        action.action().map(Action::App)
    }

    #[test]
    fn keys_map_per_design_06_section_20_2() {
        let k = |s: &str| Key::Character(s.to_owned());
        let none = Modifiers::empty();
        let show_actions = own(OwnAction::ShowActions);
        let other = own(OwnAction::FocusPane);
        let cases: Vec<LauncherCase> = vec![
            (
                Key::Named(NamedKey::ArrowUp),
                none,
                None,
                Some(LauncherKey::Up),
            ),
            (
                Key::Named(NamedKey::ArrowDown),
                none,
                None,
                Some(LauncherKey::Down),
            ),
            (
                Key::Named(NamedKey::Enter),
                none,
                None,
                Some(LauncherKey::Enter),
            ),
            (
                Key::Named(NamedKey::Escape),
                none,
                None,
                Some(LauncherKey::Escape),
            ),
            (
                Key::Named(NamedKey::Tab),
                none,
                None,
                Some(LauncherKey::Tab),
            ),
            (
                Key::Named(NamedKey::Tab),
                Modifiers::SHIFT,
                None,
                Some(LauncherKey::ShiftTab),
            ),
            // The keymap said the key opens the actions.
            (
                k("k"),
                Modifiers::META,
                show_actions,
                Some(LauncherKey::Actions),
            ),
            // Plain typing is the field's, and so is every other action.
            (k("k"), none, None, None),
            (k("k"), Modifiers::META, other, None),
            (Key::Named(NamedKey::Backspace), none, None, None),
        ];
        for (key, modifiers, action, want) in cases {
            assert_eq!(
                launcher_key(&key, modifiers, action.as_ref()),
                want,
                "{key:?} {modifiers:?}"
            );
        }
    }

    #[test]
    fn assistant_keys_are_escape_and_cancel() {
        use super::AssistantKey as K;
        type Case = (Key, Modifiers, Option<Action>, Option<K>);
        let k = |s: &str| Key::Character(s.to_owned());
        let none = Modifiers::empty();
        let cancel = Some(Action::Standard(StandardAction::Cancel));
        let cases: Vec<Case> = vec![
            (Key::Named(NamedKey::Escape), none, None, Some(K::Escape)),
            (Key::Named(NamedKey::Escape), Modifiers::SHIFT, None, None),
            (Key::Named(NamedKey::Enter), none, None, None),
            (k("."), Modifiers::META, cancel, Some(K::Stop)),
            (k("."), none, None, None),
            (k(","), Modifiers::META, None, None),
        ];
        for (key, modifiers, action, want) in cases {
            assert_eq!(
                assistant_key(&key, modifiers, action.as_ref()),
                want,
                "{key:?} {modifiers:?}"
            );
        }
    }
}
