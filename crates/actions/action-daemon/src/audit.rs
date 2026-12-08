//! The router's event log: each record the router makes is one `tracing` event, which the
//! journal keeps. The record is the serde form of `AuditRecord` (ids, kinds, decisions and codes,
//! never content), in the `record` field; `kind` names which record it is.

use action_core::{AuditRecord, EventSink};

/// Writes the router's records to the journal as `tracing` events.
#[derive(Debug, Clone, Copy, Default)]
pub struct JournalSink;

impl EventSink for JournalSink {
    fn append(&self, record: AuditRecord) {
        match serde_json::to_value(&record) {
            Ok(value) => {
                let kind = value
                    .get("kind")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("unknown");
                tracing::info!(target: "bardo_actiond::audit", kind, record = %value, "audit");
            }
            Err(error) => {
                tracing::error!(%error, "an audit record could not be written as JSON");
            }
        }
    }
}
