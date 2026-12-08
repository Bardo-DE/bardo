//! The router's trace span: one `execute_tool` span for each action call.
//!
//! A span carries ids, action names, the effect class and the ruling, and nothing a person wrote
//! or an app returned: the builder takes typed values, never text of an argument or a result, so
//! there is nothing to leak.

use crate::prepared::Prepared;
use permission_core::Ruling;
use tracing::Span;

/// How a ruling reads in a span.
fn ruling_word(ruling: &Ruling) -> &'static str {
    match ruling {
        Ruling::Deny(_) => "deny",
        Ruling::Ask(_) => "ask",
        Ruling::Allow(_) => "allow",
    }
}

/// The span of one action call: which action, its call id and session, its effect class and
/// the ruling the policy gave it.
pub fn execute_tool(p: &Prepared) -> Span {
    let action = format!("{}.{}", p.request.action.app, p.request.action.name);
    let session = p
        .who
        .session
        .as_ref()
        .map_or_else(String::new, ToString::to_string);
    tracing::info_span!(
        "execute_tool",
        actions.tool = %action,
        actions.call = p.id.0,
        actions.session = %session,
        actions.effect = p.decl.effect.slug(),
        actions.ruling = ruling_word(&p.ruling),
    )
}
