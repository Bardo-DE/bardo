//! What the person is looking at, as an app reports it. [`ContextSnapshot`] is the app's answer;
//! text carries labels.

use account_core::AppName;
use action_vocab::{CharCount, EntityRef, TextTargetRef, ViewName};
use base_ids::Count;
use provenance::{EntityKind, Labelled};
use serde::{Deserialize, Serialize};

/// What the user is looking at in one window: the `Context` call's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextSnapshot {
    /// The app.
    pub app: AppName,
    /// The window title.
    pub window: Labelled<String>,
    /// Where in the app.
    pub here: Here,
    /// What is selected.
    pub selection: Selection,
    /// What is on screen.
    pub visible: Visible,
    /// The editable text field, if any.
    pub text_target: TextTarget,
    /// `Private` windows are reported as the app alone.
    pub privacy: WindowPrivacy,
}

/// Where in an app the person is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum Here {
    /// Nowhere in particular.
    Nowhere,
    /// Looking at one thing.
    Entity(EntityRef),
    /// In a view, perhaps with a query.
    View {
        /// Which view.
        view: ViewName,
        /// What they searched for.
        query: Option<Labelled<String>>,
    },
}

/// What is selected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum Selection {
    /// Nothing.
    Nothing,
    /// These things.
    Entities {
        /// Their kind.
        kind: EntityKind,
        /// Which.
        items: Vec<EntityRef>,
    },
    /// Some text.
    Text(Labelled<String>),
    /// These files.
    Files(Vec<action_vocab::FileRef>),
}

/// What is on screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visible {
    /// The kind of the listed things, if one.
    pub kind: Option<EntityKind>,
    /// Those in view (capped by the app).
    pub items: Vec<EntityRef>,
    /// How many there are in all.
    pub total: Count,
}

/// An editable field, if the focus is in one. Password and PIN fields are never reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum TextTarget {
    /// No field.
    None,
    /// This field.
    Field(EditTarget),
}

/// A live text field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditTarget {
    /// The app's token for the field.
    pub field: TextTargetRef,
    /// What the field is for.
    pub purpose: TextPurpose,
    /// The selected span.
    pub selection: CharRange,
    /// The text around the caret.
    pub around: Labelled<String>,
}

/// A span of characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CharRange {
    /// The first character.
    pub from: CharCount,
    /// One past the last.
    pub to: CharCount,
}

/// What a text field is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextPurpose {
    /// Plain text.
    Plain,
    /// Rich text.
    Rich,
    /// Code.
    Code,
    /// A search box.
    Search,
}

/// Whether a window may be described to an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowPrivacy {
    /// Ordinary.
    Normal,
    /// Private: the router drops everything but the app.
    Private,
}
