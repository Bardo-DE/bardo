//! The actions service's permission model: how a call is judged, what the person has allowed, and the limits
//! and rules that hold regardless. Strictness and rulings, the modes and their rows, grants
//! (per action and per Space), standing grants and the offer rule that decides when to offer one,
//! limits, the rule files and the admin floor, and the outside agent's own actions and the
//! commands it runs (`exec_*`, `execute`).
//!
//! Pure and portable: serde, `sandbox` for path covers, `url` for host patterns, `action-vocab`
//! for ids and values, `action-manifest` for what an action declares, `account-core` for app names
//! and consent and `prov` for who and what. No clock, no files.

mod agent_app;
mod exec_derive;
mod exec_facts;
mod exec_reach;
mod execute;
mod floor;
mod grant;
mod grant_space;
mod limit;
mod mode;
mod review;
mod rules;
mod sinks;
mod space_access;
mod standing;
mod standing_match;
mod standing_offer;

pub use agent_app::{
    ACP_AGENT_APP, FILES_READ, FILES_SENSITIVE, FILES_WRITE, PermissionKind, REPORTED,
    TERMINAL_RUN, approves, covers_approval, is_agent_action,
};
pub use agent_app::{action as acp_agent_action, app as acp_agent_app};
pub use exec_derive::{Derivation, MIN_TOKEN, Served};
pub use exec_facts::{
    DERIVES_OWN, DERIVES_PARAM, DERIVES_READ, ExecFacts, NETWORK_CLOSED, NETWORK_OPEN,
    NETWORK_PARAM, derives_choice, network_choice,
};
pub use exec_reach::{NetPrograms, net_reach};
pub use execute::{CannotSandboxError, EXECUTE_AS, SandboxState};
pub use floor::{Floor, FloorEntry, FloorError, FloorFile, LockedRow};
pub use grant::{
    ActionGrant, ActionGrantKey, GrantCaller, GrantTarget, ProgramName, ProgramNameError,
};
pub use grant_space::{
    Ended, GrantEnd, GrantListError, KnownSpaces, Reconciled, decode_grants, reconcile,
    without_space,
};
pub use limit::{
    Level, Limit, LimitCall, LimitCaller, LimitKey, LimitLevel, LimitMaker, LimitNote, LimitScope,
    Limited, NotATighteningError, decode_limits, encode_limits, limited, limits_with,
    limits_without,
};
pub use mode::{AskOrRun, Mode, ModeRows, RowSets};
pub use review::{AskReason, BreakerTrip, DenyCode, PolicyId, Ruling, Strictness};
pub use rules::{RuleFile, generated_rules, rule_ids, rule_text, with_rule, without_rule};
pub use sinks::{SessionSaw, SinkIntegrity};
pub use space_access::{SpaceAccess, SpaceError, space_access};
pub use standing::{
    AddressError, CommandError, CommandPrefix, Domain, DomainError, Recipient, ScopeKind,
    StandingFileError, StandingGrant, StandingGrantId, StandingIdError, StandingScope,
    decode_standing, encode_standing, held_with, held_without,
};
pub use standing_match::{ArgFacts, CallFacts, find_standing_for};
pub use standing_offer::{
    AlwaysOffer, AskFacts, Withheld, blocker, holds_standing, may_offer, scope_for,
};
