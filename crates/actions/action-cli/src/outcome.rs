//! What a successful run prints as JSON: `{vocab, outcome, undo, entities}` for a call, with the
//! things the outcome mentions listed apart so a script can pass them to the next command
//! (`<kind>:<key>`).

use action_core::{ContextSnapshot, Follow, Here, Hit, Outcome, Preview, Selection};
use action_vocab::{IntentsVocab, UndoId, Value as Val};
use provenance::EntityId;
use serde_json::{Value, json};

/// One thing as `{app, kind, key}`.
pub fn entity_json(id: &EntityId) -> Value {
    json!({ "app": id.app, "kind": id.kind, "key": id.key })
}

/// A thing as the words a later command takes.
pub fn entity_word(id: &EntityId) -> String {
    format!("{}:{}", id.kind, id.key)
}

fn value_things(value: &Val, things: &mut Vec<EntityId>) {
    match value {
        Val::Entity(e) => things.push(e.clone()),
        Val::Entities(es) => things.extend(es.iter().cloned()),
        Val::List(items) => items.iter().for_each(|v| value_things(v, things)),
        Val::Record(fields) => fields.values().for_each(|v| value_things(v, things)),
        _ => {}
    }
}

/// The things an outcome names, each once, in order.
pub fn mentioned(outcome: &Outcome) -> Vec<EntityId> {
    let mut things = Vec::new();
    if let Some(value) = &outcome.value {
        value_things(&value.value, &mut things);
    }
    if let Follow::Open(e) = &outcome.follow {
        things.push(e.clone());
    }
    if let Preview::List(list) = &outcome.show {
        things.extend(list.iter().map(|r| r.id.clone()));
    }
    let mut seen = Vec::new();
    things.retain(|t| {
        let fresh = !seen.contains(t);
        seen.push(t.clone());
        fresh
    });
    things
}

/// A finished call.
pub fn outcome_json(outcome: &Outcome, undo: Option<UndoId>) -> Value {
    let things = mentioned(outcome);
    json!({
        "vocab": IntentsVocab::CURRENT,
        "outcome": {
            "said": outcome.said,
            "value": outcome.value.as_ref().map(|v| &v.value),
            "show": outcome.show,
            "follow": outcome.follow,
        },
        "undo": undo.map(|id| json!({ "id": id.0 })),
        "entities": things.iter().map(entity_json).collect::<Vec<_>>(),
    })
}

/// A dry run.
pub fn dry_run_json(preview: &Preview) -> Value {
    json!({ "vocab": IntentsVocab::CURRENT, "preview": preview, "entities": [] })
}

/// A search.
pub fn hits_json(hits: &[Hit]) -> Value {
    json!({
        "vocab": IntentsVocab::CURRENT,
        "hits": hits.iter().map(|h| json!({
            "entity": entity_json(&h.entity.id),
            "title": h.entity.title.value,
            "subtitle": h.entity.subtitle.value,
            "why": h.why,
        })).collect::<Vec<_>>(),
        "entities": hits.iter().map(|h| entity_json(&h.entity.id)).collect::<Vec<_>>(),
    })
}

/// What the app shows now.
pub fn context_json(view: &ContextSnapshot) -> Value {
    let mut things: Vec<Value> = view
        .visible
        .items
        .iter()
        .map(|l| entity_json(&l.id))
        .collect();
    if let Selection::Entities { items, .. } = &view.selection {
        things.extend(items.iter().map(|l| entity_json(&l.id)));
    }
    if let Here::Entity(line) = &view.here {
        things.push(entity_json(&line.id));
    }
    json!({
        "vocab": IntentsVocab::CURRENT,
        "context": view,
        "entities": things,
    })
}
