//! The log line for a call the policy point could not evaluate. The ruling is already the
//! stricter reading (see `permission_policy::Pdp::decide_checked`); this says why.

use permission_policy::Ruled;

/// Logs each evaluation fault of `ruled`.
pub fn log_faults(ruled: &Ruled) {
    for fault in &ruled.faults {
        tracing::warn!(
            query = fault.query,
            cause = %fault.cause,
            "policy point could not evaluate; the ruling is the stricter reading"
        );
    }
}
