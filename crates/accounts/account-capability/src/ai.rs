//! The language-model kind (design/31 §2.3): what an API-key account serves. Feature sets are
//! sets of variants, never flags.

use base_ids::Tokens;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A language model.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LlmCap {
    /// What it can do beyond plain text in, text out.
    pub features: BTreeSet<LlmFeature>,
    /// The context window.
    pub context: Tokens,
    /// The longest reply.
    pub max_output: Tokens,
    /// The request format it is reached with.
    pub wire: LlmWire,
}

/// One language-model feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LlmFeature {
    /// Multi-turn chat.
    Chat,
    /// Tool (function) calls.
    Tools,
    /// Images in the prompt.
    Vision,
    /// Audio in the prompt.
    AudioIn,
    /// PDF documents in the prompt.
    Pdf,
    /// Replies constrained to a JSON schema.
    StructuredOutput,
    /// Extended reasoning before the reply.
    Reasoning,
    /// Server-side prompt caching.
    PromptCache,
}

/// The request format a model is reached with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LlmWire {
    /// OpenAI-compatible Chat Completions.
    ChatCompletions,
    /// `OpenAI` Responses.
    Responses,
    /// Anthropic Messages.
    Messages,
    /// Gemini generateContent.
    GenerateContent,
}
