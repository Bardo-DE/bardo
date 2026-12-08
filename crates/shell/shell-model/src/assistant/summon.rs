//! Where a summon goes: the launcher opens as the prompt, or, when it is already the prompt,
//! closes (a launcher opened for the search switches into the prompt in place, and back).
//! A pure machine; the service carries each [`SummonOut`] out.

use base_machine::machine::{Elapsed, Machine};
use base_machine::time::stamp::Stamp;
use shell_launcher::{LauncherMode, WindowKey};

/// What a summon finds when it arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FocusFacts {
    /// The focused window.
    pub window: Option<WindowKey>,
    /// The panel's mode while it is showing; `None` when it is not.
    pub launcher: Option<LauncherMode>,
}

/// Where the launcher's assistant mode came from, which decides how leaving it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LauncherOrigin {
    /// Opened for the summon, over this window.
    Fresh {
        /// The window it was summoned over.
        window: Option<WindowKey>,
    },
    /// The search palette switched in place; leaving restores the search.
    FromSearch,
}

/// Where a summon is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Summon {
    /// Nothing summoned.
    #[default]
    Rest,
    /// The launcher is the prompt.
    InLauncher {
        /// How it came to be.
        origin: LauncherOrigin,
    },
}

/// What moves the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SummonIn {
    /// A summon, with what it found.
    Summon(FocusFacts),
    /// The panel closed.
    LauncherClosed,
    /// Put the assistant away.
    Dismiss,
    /// The clock woke the machine, which it never asks for: nothing changes.
    Elapsed,
}

impl From<Elapsed> for SummonIn {
    fn from(_: Elapsed) -> SummonIn {
        SummonIn::Elapsed
    }
}

/// What the machine asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SummonOut {
    /// Show the launcher in `mode`, over `window`.
    OpenLauncher {
        /// The mode.
        mode: LauncherMode,
        /// The window it opens over.
        window: Option<WindowKey>,
    },
    /// Change the open launcher's mode in place.
    SwitchLauncher(LauncherMode),
    /// Hide the launcher.
    CloseLauncher,
}

impl Machine for Summon {
    type In = SummonIn;
    type Out = SummonOut;
    type Params = ();
    type Ctx = ();

    fn step(self, input: SummonIn, _at: Stamp, (): &(), (): &()) -> (Summon, Vec<SummonOut>) {
        match (self, input) {
            (Summon::Rest, SummonIn::Summon(facts)) => summoned(facts),
            (Summon::InLauncher { origin }, SummonIn::Summon(_) | SummonIn::Dismiss) => {
                (Summon::Rest, leave(origin))
            }
            (Summon::InLauncher { .. }, SummonIn::LauncherClosed) => (Summon::Rest, Vec::new()),
            (state, _) => (state, Vec::new()),
        }
    }

    fn wake(&self) -> Option<Stamp> {
        None
    }
}

/// A summon arriving at rest: the open search palette becomes the prompt, an open prompt that
/// nothing here opened closes, and with no launcher a fresh one opens as the prompt.
fn summoned(facts: FocusFacts) -> (Summon, Vec<SummonOut>) {
    let FocusFacts { window, launcher } = facts;
    match launcher {
        Some(LauncherMode::Search) => (
            Summon::InLauncher {
                origin: LauncherOrigin::FromSearch,
            },
            vec![SummonOut::SwitchLauncher(LauncherMode::Assistant)],
        ),
        Some(LauncherMode::Assistant) => (Summon::Rest, vec![SummonOut::CloseLauncher]),
        None => (
            Summon::InLauncher {
                origin: LauncherOrigin::Fresh { window },
            },
            vec![SummonOut::OpenLauncher {
                mode: LauncherMode::Assistant,
                window,
            }],
        ),
    }
}

/// Leaving the launcher's assistant mode: back to the search it came from, or closed.
fn leave(origin: LauncherOrigin) -> Vec<SummonOut> {
    match origin {
        LauncherOrigin::FromSearch => vec![SummonOut::SwitchLauncher(LauncherMode::Search)],
        LauncherOrigin::Fresh { .. } => vec![SummonOut::CloseLauncher],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Option<WindowKey> = Some(WindowKey(7));

    fn facts(launcher: Option<LauncherMode>) -> FocusFacts {
        FocusFacts {
            window: WINDOW,
            launcher,
        }
    }

    fn fresh() -> Summon {
        Summon::InLauncher {
            origin: LauncherOrigin::Fresh { window: WINDOW },
        }
    }

    fn from_search() -> Summon {
        Summon::InLauncher {
            origin: LauncherOrigin::FromSearch,
        }
    }

    type Case = (&'static str, Summon, SummonIn, Summon, Vec<SummonOut>);

    #[test]
    fn summon_table() {
        let open = SummonOut::OpenLauncher {
            mode: LauncherMode::Assistant,
            window: WINDOW,
        };
        let cases: Vec<Case> = vec![
            (
                "rest, nothing open: the launcher opens as the prompt",
                Summon::Rest,
                SummonIn::Summon(facts(None)),
                fresh(),
                vec![open],
            ),
            (
                "rest, search open: the palette becomes the prompt",
                Summon::Rest,
                SummonIn::Summon(facts(Some(LauncherMode::Search))),
                from_search(),
                vec![SummonOut::SwitchLauncher(LauncherMode::Assistant)],
            ),
            (
                "rest, prompt open and not ours: close it",
                Summon::Rest,
                SummonIn::Summon(facts(Some(LauncherMode::Assistant))),
                Summon::Rest,
                vec![SummonOut::CloseLauncher],
            ),
            (
                "in a fresh launcher, summoned again: close it",
                fresh(),
                SummonIn::Summon(facts(Some(LauncherMode::Assistant))),
                Summon::Rest,
                vec![SummonOut::CloseLauncher],
            ),
            (
                "in a palette that switched, summoned again: back to the search",
                from_search(),
                SummonIn::Summon(facts(Some(LauncherMode::Assistant))),
                Summon::Rest,
                vec![SummonOut::SwitchLauncher(LauncherMode::Search)],
            ),
            (
                "dismissed from a fresh launcher: close it",
                fresh(),
                SummonIn::Dismiss,
                Summon::Rest,
                vec![SummonOut::CloseLauncher],
            ),
            (
                "the panel closed: at rest, nothing to do",
                fresh(),
                SummonIn::LauncherClosed,
                Summon::Rest,
                vec![],
            ),
            (
                "dismissed at rest: nothing",
                Summon::Rest,
                SummonIn::Dismiss,
                Summon::Rest,
                vec![],
            ),
        ];
        for (name, from, input, next, outs) in cases {
            let (state, out) = from.step(input, Stamp(0), &(), &());
            assert_eq!(state, next, "{name}: state");
            assert_eq!(out, outs, "{name}: outputs");
        }
    }

    #[test]
    fn a_summon_has_no_wake() {
        assert_eq!(fresh().wake(), None);
    }
}
