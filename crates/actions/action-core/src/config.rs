//! The proposed values the specs name, as one typed configuration with the defaults, and the
//! table of settings rows that carry them. The actions service never reads settings itself: the
//! settings app owns the keys, and the daemons receive an [`AgentConfig`].

use action_vocab::{Millis, Seconds};
use base_ids::Count;
use permission_core::{Mode, RowSets};
use serde::{Deserialize, Serialize};

/// When the breaker trips (`agent.breaker.*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BreakerLimits {
    /// Denials in a row (3).
    pub consecutive: Count,
    /// Denials among the last `window` decisions (10).
    pub recent: Count,
    /// How many decisions the recent count looks back over (50).
    pub window: Count,
    /// Different arguments for one goal before it counts as probing (3).
    pub probing: Count,
}

/// How long the undo history keeps what agents did (24 hours).
pub const UNDO_KEEP: Seconds = Seconds(24 * 3600);

fn proceed_within() -> Millis {
    Millis(10_000)
}

/// Every proposed value in one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentConfig {
    /// `agent.start_mode`: the mode a new session starts in.
    #[serde(default)]
    pub start_mode: Mode,
    /// `agent.auto.*` and `agent.manual.*`: what each mode does without asking.
    #[serde(default)]
    pub rows: RowSets,
    /// `agent.mass_at`: more things than this in one call asks (20).
    pub mass_at: Count,
    /// `agent.confirm.expiry_s` (120).
    pub confirm_expiry: Seconds,
    /// `agent.confirm.proceed_ms`: how long a watching requester has to say `Proceed` before a
    /// step that must ask the person is refused unasked (10 s).
    #[serde(default = "proceed_within")]
    pub confirm_proceed: Millis,
    /// `agent.breaker.*`.
    pub breaker: BreakerLimits,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            start_mode: Mode::Auto,
            rows: RowSets::default(),
            mass_at: Count(20),
            confirm_expiry: Seconds(120),
            confirm_proceed: proceed_within(),
            breaker: BreakerLimits {
                consecutive: Count(3),
                recent: Count(10),
                window: Count(50),
                probing: Count(3),
            },
        }
    }
}

/// A settings value as a row carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingValue {
    /// A number in the row's unit.
    Number(i64),
    /// One word of a closed set.
    Word(&'static str),
}

/// One settings row the actions service's daemons read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingRow {
    /// The key.
    pub key: &'static str,
    /// The proposed default.
    pub default: SettingValue,
}

const fn n(key: &'static str, v: i64) -> SettingRow {
    SettingRow {
        key,
        default: SettingValue::Number(v),
    }
}

const fn w(key: &'static str, v: &'static str) -> SettingRow {
    SettingRow {
        key,
        default: SettingValue::Word(v),
    }
}

/// Every row, in the order the settings app lists them.
pub const SETTING_ROWS: &[SettingRow] = &[
    w("agent.start_mode", "auto"),
    w("agent.auto.inside", "runs"),
    w("agent.auto.other", "check"),
    w("agent.auto.send", "asks"),
    w("agent.auto.delete", "asks"),
    w("agent.auto.screen", "once"),
    w("agent.manual.inside", "asks"),
    w("agent.manual.other", "asks"),
    w("agent.manual.send", "asks"),
    w("agent.manual.delete", "asks"),
    w("agent.manual.screen", "each"),
    n("agent.mass_at", 20),
    n("agent.confirm.expiry_s", 120),
    n("agent.confirm.proceed_ms", 10_000),
    n("agent.breaker.consecutive", 3),
    n("agent.breaker.recent", 10),
];

impl AgentConfig {
    /// What this configuration holds for `key`, in the row's unit; none for an unknown key.
    #[must_use]
    pub fn value(&self, key: &str) -> Option<SettingValue> {
        let num = |v: i64| Some(SettingValue::Number(v));
        let c = |count: Count| i64::from(count.0);
        match key {
            "agent.start_mode" => Some(SettingValue::Word(self.start_mode.word())),
            "agent.auto.inside" => Some(SettingValue::Word(self.rows.auto.inside.word())),
            "agent.auto.other" => Some(SettingValue::Word(self.rows.auto.other.word())),
            "agent.auto.send" => Some(SettingValue::Word(self.rows.auto.send.word())),
            "agent.auto.delete" => Some(SettingValue::Word(self.rows.auto.delete.word())),
            "agent.auto.screen" => Some(SettingValue::Word(self.rows.auto.screen.word())),
            "agent.manual.inside" => Some(SettingValue::Word(self.rows.manual.inside.word())),
            "agent.manual.other" => Some(SettingValue::Word(self.rows.manual.other.word())),
            "agent.manual.send" => Some(SettingValue::Word(self.rows.manual.send.word())),
            "agent.manual.delete" => Some(SettingValue::Word(self.rows.manual.delete.word())),
            "agent.manual.screen" => Some(SettingValue::Word(self.rows.manual.screen.word())),
            "agent.mass_at" => num(c(self.mass_at)),
            "agent.confirm.expiry_s" => num(i64::from(self.confirm_expiry.0)),
            "agent.confirm.proceed_ms" => num(i64::from(self.confirm_proceed.0)),
            "agent.breaker.consecutive" => num(c(self.breaker.consecutive)),
            "agent.breaker.recent" => num(c(self.breaker.recent)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_settings_row_carries_the_default_of_the_configuration() {
        let config = AgentConfig::default();
        for row in SETTING_ROWS {
            assert_eq!(config.value(row.key), Some(row.default), "row {}", row.key);
        }
    }

    #[test]
    fn row_keys_are_unique_and_namespaced() {
        let mut seen = std::collections::BTreeSet::new();
        for row in SETTING_ROWS {
            assert!(seen.insert(row.key), "duplicate {}", row.key);
            assert!(row.key.starts_with("agent."), "{}", row.key);
        }
    }
}
