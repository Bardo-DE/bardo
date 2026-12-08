//! Which wanted profile names the config does not define, so each is reported once per config
//! generation. Pure: the decision is a value; the host prints the line.

use std::collections::BTreeSet;
use std::fmt;

use super::{ProfileName, Profiles};

/// Names listed per config generation. The desktop can ask for any name it likes, so what is kept
/// and reported is bounded; the rest are counted as one line.
const MAX_LISTED: usize = 64;

/// The undefined names already reported since the config last changed; a new generation of the
/// config starts from `Unknowns::default()`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Unknowns {
    listed: BTreeSet<ProfileName>,
    /// Whether the "more names" line has been written this generation.
    overflow_said: bool,
}

/// What asking for a profile calls for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnknownNotice {
    /// The first ask for a name the config does not define.
    Undefined(ProfileName),
    /// More undefined names than are listed; said once.
    TooMany,
}

impl Unknowns {
    /// `name` was wanted under `profiles`: the notice it earns and the names reported now.
    #[must_use]
    pub fn note(
        mut self,
        name: &ProfileName,
        profiles: &Profiles,
    ) -> (Self, Option<UnknownNotice>) {
        if profiles.defines(name) || self.listed.contains(name) {
            return (self, None);
        }
        if self.listed.len() < MAX_LISTED {
            self.listed.insert(name.clone());
            return (self, Some(UnknownNotice::Undefined(name.clone())));
        }
        if self.overflow_said {
            return (self, None);
        }
        (
            Self {
                overflow_said: true,
                ..self
            },
            Some(UnknownNotice::TooMany),
        )
    }
}

impl fmt::Display for UnknownNotice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnknownNotice::Undefined(name) => {
                write!(f, "profile \"{name}\" is not defined; using default")
            }
            UnknownNotice::TooMany => write!(
                f,
                "more than {MAX_LISTED} undefined profile names were asked for; not listing the rest"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigLayer, ConfigSource, Layers};

    fn name(s: &str) -> ProfileName {
        ProfileName::parse(s).unwrap()
    }

    fn builtin() -> Profiles {
        Layers::builtin_only().resolve().0
    }

    /// The built-in profiles plus a user profile called `notes`.
    fn with_notes() -> Profiles {
        let (user, _) = ConfigLayer::parse(
            "[profile.notes]\ninherits = \"default\"\n",
            ConfigSource::User,
        );
        Layers::builtin_only().with_user(user).resolve().0
    }

    fn line(s: &str) -> String {
        format!("profile \"{s}\" is not defined; using default")
    }

    #[test]
    fn an_undefined_name_is_reported_once_per_config_generation() {
        // Each step is a focus under the profiles named, or a config change (`None`).
        enum Step {
            Focus(&'static str, fn() -> Profiles),
            ConfigChanged,
        }
        type Case = (&'static str, &'static [(Step, Option<&'static str>)]);
        let cases: &[Case] = &[
            (
                "defined profiles are silent, default included",
                &[
                    (Step::Focus("default", builtin), None),
                    (Step::Focus("terminal", builtin), None),
                ],
            ),
            (
                "an undefined name logs the first time only",
                &[
                    (Step::Focus("mystery", builtin), Some("mystery")),
                    (Step::Focus("mystery", builtin), None),
                    (Step::Focus("mystery", builtin), None),
                ],
            ),
            (
                "each name is reported on its own",
                &[
                    (Step::Focus("one", builtin), Some("one")),
                    (Step::Focus("two", builtin), Some("two")),
                    (Step::Focus("one", builtin), None),
                ],
            ),
            (
                "a config change lets it be reported again",
                &[
                    (Step::Focus("mystery", builtin), Some("mystery")),
                    (Step::ConfigChanged, None),
                    (Step::Focus("mystery", builtin), Some("mystery")),
                ],
            ),
            (
                "a name the new config defines is silent",
                &[
                    (Step::Focus("notes", builtin), Some("notes")),
                    (Step::ConfigChanged, None),
                    (Step::Focus("notes", with_notes), None),
                ],
            ),
        ];
        for (case, steps) in cases {
            let mut unknowns = Unknowns::default();
            for (i, (step, want)) in steps.iter().enumerate() {
                let got = match step {
                    Step::Focus(n, profiles) => {
                        let (next, notice) = unknowns.clone().note(&name(n), &profiles());
                        unknowns = next;
                        notice.map(|notice| notice.to_string())
                    }
                    Step::ConfigChanged => {
                        unknowns = Unknowns::default();
                        None
                    }
                };
                assert_eq!(got, want.map(line), "{case}, step {i}");
            }
        }
    }

    #[test]
    fn names_beyond_the_listing_are_said_once_and_the_set_stays_small() {
        let profiles = builtin();
        let (unknowns, notices) = (0..MAX_LISTED + 5).fold(
            (Unknowns::default(), Vec::new()),
            |(unknowns, mut notices), i| {
                let (next, notice) = unknowns.note(&name(&format!("n{i}")), &profiles);
                notices.push(notice);
                (next, notices)
            },
        );
        assert_eq!(unknowns.listed.len(), MAX_LISTED);
        let said: Vec<_> = notices
            .iter()
            .filter(|n| matches!(n, Some(UnknownNotice::TooMany)))
            .collect();
        assert_eq!(said.len(), 1, "one overflow line in all");
        assert_eq!(
            notices
                .iter()
                .filter(|n| matches!(n, Some(UnknownNotice::Undefined(_))))
                .count(),
            MAX_LISTED
        );
        let (again, _) = Unknowns::default().note(&name("n0"), &profiles);
        assert_eq!(
            again.listed.len(),
            1,
            "a config change starts the count over"
        );
    }
}
