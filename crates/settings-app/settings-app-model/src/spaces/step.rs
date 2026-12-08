//! The Spaces list's one transition: `(state, input) -> (state, effects)`. Remove asks first.

use crate::Absence;
use crate::Live;

/// A desktop-wide Space's id, as the registry names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpaceKey(pub String);

/// One Space of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceRow {
    /// Its id.
    pub id: SpaceKey,
    /// What the person called it.
    pub name: String,
}

/// What is asked of the person about a Space's removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovalAsk {
    /// The Space.
    pub space: SpaceKey,
    /// Its name, as the person called it.
    pub name: String,
}

impl RemovalAsk {
    /// The question for `space`.
    #[must_use]
    pub fn of(space: SpaceKey, name: String) -> RemovalAsk {
        RemovalAsk { space, name }
    }
}

/// A list that is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacesReady {
    /// The Spaces, in the order they were made.
    pub rows: Vec<SpaceRow>,
    /// Where a removal stands.
    pub stage: RemovalStage,
}

/// Where a removal stands: nothing, a question about one, or one under way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovalStage {
    /// No removal is asked or under way.
    Idle,
    /// The person is asked about a removal.
    Asking(RemovalAsk),
    /// The Space whose removal is under way: nothing else is asked meanwhile.
    Removing(SpaceKey),
}

impl RemovalStage {
    /// The stage once the removal ended: a removal under way is over, anything else is as it was.
    fn ended(self) -> RemovalStage {
        match self {
            RemovalStage::Removing(_) => RemovalStage::Idle,
            other => other,
        }
    }
}

/// Where the list stands.
pub type SpacesState = Live<SpacesReady>;

/// What happened to the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpacesInput {
    /// The registry was read.
    Found(Result<Vec<SpaceRow>, Absence>),
    /// The person pressed Remove on a Space.
    AskRemove(SpaceKey),
    /// The person confirmed the removal.
    Confirm,
    /// The person called the removal off.
    Cancel,
    /// The removal ended: the registry no longer lists the Space, or why it still does.
    Removed(Result<(), String>),
}

/// What the caller must do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpacesEffect {
    /// Ask the registry to remove the Space.
    Remove {
        /// The Space.
        space: SpaceKey,
    },
    /// Read the registry again.
    Reload,
    /// Tell the person something went wrong.
    Tell(String),
}

/// The state after `input`, and what to do about it.
pub fn spaces_step(state: SpacesState, input: SpacesInput) -> (SpacesState, Vec<SpacesEffect>) {
    match input {
        SpacesInput::Found(read) => (state.found(read, fresh, refreshed), vec![]),
        other => state.inner(|ready| ready_step(ready, other)),
    }
}

/// The list once the registry is first read.
fn fresh(rows: Vec<SpaceRow>) -> SpacesReady {
    SpacesReady {
        rows,
        stage: RemovalStage::Idle,
    }
}

/// The list read again: the question stays while its Space is still listed.
fn refreshed(ready: SpacesReady, rows: Vec<SpaceRow>) -> SpacesReady {
    let stage = match ready.stage {
        RemovalStage::Asking(ask) if !rows.iter().any(|row| row.id == ask.space) => {
            RemovalStage::Idle
        }
        other => other,
    };
    SpacesReady { rows, stage }
}

fn ready_step(mut ready: SpacesReady, input: SpacesInput) -> (SpacesReady, Vec<SpacesEffect>) {
    let mut effects = Vec::new();
    match input {
        SpacesInput::AskRemove(key) if !matches!(ready.stage, RemovalStage::Removing(_)) => {
            ready.stage = ready
                .rows
                .iter()
                .find(|row| row.id == key)
                .map_or(RemovalStage::Idle, |row| {
                    RemovalStage::Asking(RemovalAsk::of(row.id.clone(), row.name.clone()))
                });
        }
        SpacesInput::Confirm => {
            ready.stage = match ready.stage {
                RemovalStage::Asking(ask) => {
                    effects.push(SpacesEffect::Remove {
                        space: ask.space.clone(),
                    });
                    RemovalStage::Removing(ask.space)
                }
                other => other,
            };
        }
        SpacesInput::Cancel => {
            ready.stage = match ready.stage {
                RemovalStage::Asking(_) => RemovalStage::Idle,
                other => other,
            };
        }
        SpacesInput::Removed(Ok(())) => {
            ready.stage = ready.stage.ended();
            effects.push(SpacesEffect::Reload);
        }
        SpacesInput::Removed(Err(why)) => {
            ready.stage = ready.stage.ended();
            effects.push(SpacesEffect::Tell(why));
            effects.push(SpacesEffect::Reload);
        }
        SpacesInput::AskRemove(_) | SpacesInput::Found(_) => {}
    }
    (ready, effects)
}
