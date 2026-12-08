//! The need for the language-model kind. A set is a subset the offer must contain; a number is a
//! minimum.
//!
//! The need grows by adding a minimum, so it is `#[non_exhaustive]` and built with `new`.

use crate::short::{Shortfall, Wants, first_short};
use account_capability::{LlmCap, LlmFeature};
use base_ids::Tokens;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A language model.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LlmNeed {
    /// Features it must have.
    pub features: BTreeSet<LlmFeature>,
    /// At least this context window.
    pub context: Tokens,
}

impl LlmNeed {
    /// A language model with these features and at least this context window.
    #[must_use]
    pub fn new(features: BTreeSet<LlmFeature>, context: Tokens) -> Self {
        Self { features, context }
    }
}

/// What an app asks when it wants "AI access", never one key: a language model that can chat, with
/// any context window.
#[must_use]
pub fn llm_need() -> crate::Need {
    crate::Need::Llm(LlmNeed::new([LlmFeature::Chat].into(), Tokens(0)))
}

impl Wants<LlmCap> for LlmNeed {
    fn short_of(&self, offer: &LlmCap) -> Option<Shortfall> {
        first_short(&[
            (
                self.features.is_subset(&offer.features),
                Shortfall::Features,
            ),
            // A window of zero is one nobody stated (a server of the person's own lists its
            // models and no limits): it is not known to be too small.
            (
                offer.context.0 == 0 || offer.context >= self.context,
                Shortfall::Context,
            ),
        ])
    }
}
