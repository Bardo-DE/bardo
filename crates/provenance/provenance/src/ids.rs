//! The ids the router and its callers share. Slug ids use the one id grammar; entity names carry their own.

use account_core::AppName;
use base_ids::{is_dotted_name, is_opaque, text_id};
use serde::{Deserialize, Serialize};

base_ids::slug_id!(
    /// One agent session in the action router. A slug minted by the router.
    SessionId,
    "session id"
);
text_id!(
    /// An external MCP client's name, as it introduced itself: 1 to 64 bytes, no control
    /// characters.
    ClientName,
    "client name",
    |t| is_opaque(t, 64)
);
text_id!(
    /// What kind of thing an app owns: two or more dotted `[a-z][a-z0-9_]*` elements
    /// (`mail.thread`).
    EntityKind,
    "entity kind",
    is_dotted_name
);
text_id!(
    /// An app-local key for one entity: opaque, 1 to 512 bytes, no control characters.
    EntityKey,
    "entity key",
    |t| is_opaque(t, 512)
);
text_id!(
    /// A typed action's name (`mail.thread.archive`), the same grammar as [`EntityKind`].
    ActionName,
    "action name",
    is_dotted_name
);

/// One thing an app owns, as the router, memory and the confirmation sheet name it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EntityId {
    /// The app that owns it.
    pub app: AppName,
    /// What kind of thing it is.
    pub kind: EntityKind,
    /// Which one.
    pub key: EntityKey,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_follow_their_grammars() {
        let long_key = "k".repeat(513);
        let cases: Vec<(&str, bool, bool)> = vec![
            ("mail.thread", true, true),
            ("mail.thread.archive", true, true),
            ("mail", false, false),
            ("Mail.thread", false, false),
            ("mail..thread", false, false),
            ("mail.1thread", false, false),
            ("mail.thread_x9", true, true),
            ("", false, false),
            (long_key.as_str(), false, false),
        ];
        for (text, kind_ok, action_ok) in cases {
            assert_eq!(EntityKind::parse(text).is_ok(), kind_ok, "kind {text:?}");
            assert_eq!(
                ActionName::parse(text).is_ok(),
                action_ok,
                "action {text:?}"
            );
        }
        EntityKey::parse("a/b c").unwrap();
        EntityKey::parse("").unwrap_err();
        EntityKey::parse(&"k".repeat(513)).unwrap_err();
        EntityKey::parse("a\nb").unwrap_err();
        ClientName::parse("Claude Desktop").unwrap();
        ClientName::parse("").unwrap_err();
    }
}
