//! "Always ask" and "never", the pure half: the limit a generated rule puts into a ruling.

use permission_core::{AskReason, LimitLevel, LimitNote, Limited, Ruling, StandingGrantId};

/// The "ask first" a generated rule put into `ruling`, as the sheet shows it: the rule's own
/// sentence and the id Undo removes. Like a stored limit, it outranks every standing grant.
pub fn rule_limit(ruling: &Ruling) -> Limited {
    let Ruling::Ask(why) = ruling else {
        return Limited::Free;
    };
    why.iter()
        .find_map(|reason| match reason {
            AskReason::Said { rule, why } => {
                StandingGrantId::parse(&rule.0).ok().map(|id| LimitNote {
                    id,
                    level: LimitLevel::AlwaysAsk,
                    why: why.clone(),
                    undo: true,
                })
            }
            _ => None,
        })
        .map_or(Limited::Free, Limited::Ask)
}
