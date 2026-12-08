//! The actor kind on the wire: the projection of provenance's `Actor` that
//! `bardo_desktop_v1` stamps on state changes.

use super::code::wire_enum;

wire_enum! {
    /// Who caused a change (`bardo_desktop_manager_v1.actor_kind`).
    ActorKind {
        /// The person.
        User = 0,
        /// An MCP client.
        Mcp = 1,
        /// A command-line tool.
        Cli = 2,
        /// An app.
        App = 3,
        /// A third-party agent.
        ThirdParty = 4,
        /// The system itself.
        System = 5,
        /// Not known.
        Unknown = 6,
    }
}
