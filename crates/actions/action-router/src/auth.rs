//! Who may call which member of `Intents1`: a table from member to roles, pure.

use action_vocab::CallerRole;
use action_wire::Member;

use CallerRole::{AcpAgent, App, Cli, Compositor, Control, Field, Launcher, Mcp};

/// The roles that may call `member`.
#[expect(
    clippy::match_same_arms,
    reason = "each member's roles are set out with the reason it has them, and two members happen to share a set"
)]
fn roles(member: Member) -> &'static [CallerRole] {
    match member {
        Member::Manifests => &CallerRole::ALL,
        // The owning app only; the router checks the name equals the manifest's app.
        Member::IndexPush | Member::IndexReset => &[App],
        Member::SearchQuery | Member::SearchCancel => &[Launcher, Cli, App],
        // The person's surfaces, MCP, a terminal, an app calling its own actions, and the host of
        // an external agent.
        Member::Perform => &[Launcher, Field, Mcp, Cli, App, AcpAgent],
        Member::DryRun => &[Launcher, Field, Mcp, Cli, App],
        Member::Preview | Member::Suggest => &[Launcher, Field, Mcp, App],
        // A terminal undoes only what a terminal did (`run_undo` checks the journal row).
        Member::Undo => &[Launcher, Field, Control, Cli, App],
        Member::UndoAll => &[Launcher, Field, Control, App],
        Member::Context => &[Launcher, Cli],
        Member::ControlHalt | Member::ControlState => &[Compositor, Control],
        Member::ControlResume => &[Control],
        // A terminal reads only its own rows (`control_journal` cuts the list).
        Member::ControlJournal => &[Launcher, Control, Cli],
        // The control centre shows and revokes what the terminal may do without asking.
        Member::ControlTerminalGrants
        | Member::ControlTerminalRevoke
        | Member::ControlStandingGrants
        | Member::ControlStandingRevoke => &[Control],
    }
}

/// Whether a caller in `role` may call `member`.
#[must_use]
pub fn permits(role: CallerRole, member: Member) -> bool {
    roles(member).contains(&role)
}

/// The role `roles` acts in when it calls `member`.
///
/// The first of its roles that may make the call, or `App` for a name with no role of its own that
/// may use the app-level members.
///
/// None
/// when no role of the caller may make the call.
#[must_use]
pub fn acting_role(
    roles: &std::collections::BTreeSet<CallerRole>,
    member: Member,
) -> Option<CallerRole> {
    let configured = roles.iter().copied().find(|r| permits(*r, member));
    configured.or_else(|| (roles.is_empty() && permits(App, member)).then_some(App))
}
