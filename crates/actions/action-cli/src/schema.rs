//! `describe`: the JSON Schema of an action's parameters as the command line takes them.
//!
//! The command line's forms are the schema's forms: a thing is the text `<kind>:<key>`, a link or a
//! path is text, a decimal and a duration are the text typed.

use crate::resolve::{short_name, slug};
use action_manifest::{ActionDecl, Manifest, ParamDecl, ParamNeed};
use action_vocab::ParamType;
use serde_json::{Map, Value, json};

/// The longest list of things a flag may repeat to.
const MOST_THINGS: u32 = 1000;

fn text(max: u32) -> Value {
    json!({ "type": "string", "maxLength": max })
}

fn schema_of_type(ty: &ParamType) -> Value {
    match ty {
        ParamType::Text { max, .. } => text(max.0),
        ParamType::Integer { min, max } => {
            json!({ "type": "integer", "minimum": min, "maximum": max })
        }
        ParamType::Date => json!({ "type": "string", "format": "date" }),
        ParamType::DateTime => json!({ "type": "string", "format": "date-time" }),
        ParamType::Choice(options) => {
            let ids: Vec<&str> = options.iter().map(|o| o.id.as_str()).collect();
            json!({ "type": "string", "enum": ids })
        }
        ParamType::Entities(_) => {
            json!({ "type": "array", "items": text(600), "maxItems": MOST_THINGS })
        }
        ParamType::Entity(_) => text(600),
        ParamType::Decimal { .. } | ParamType::Duration => text(40),
        ParamType::File => text(4096),
        ParamType::Url => text(2048),
        ParamType::Dynamic(_) => text(512),
    }
}

/// The JSON Schema of an action's arguments: an object with one property per parameter, the
/// required ones listed, no additional properties.
#[must_use]
pub fn json_schema(action: &ActionDecl) -> Value {
    let properties: Map<String, Value> = action
        .params
        .iter()
        .map(|p: &ParamDecl| (p.name.as_str().to_owned(), schema_of_type(&p.ty)))
        .collect();
    let required: Vec<&str> = action
        .params
        .iter()
        .filter(|p| matches!(p.need, ParamNeed::Required))
        .map(|p| p.name.as_str())
        .collect();
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn type_word(ty: &ParamType) -> &'static str {
    match ty {
        ParamType::Text { .. } | ParamType::Dynamic(_) => "text",
        ParamType::Integer { .. } => "integer",
        ParamType::Decimal { .. } => "decimal",
        ParamType::Date => "date",
        ParamType::DateTime => "datetime",
        ParamType::Duration => "duration",
        ParamType::Choice(_) => "choice",
        ParamType::Entity(_) => "entity",
        ParamType::Entities(_) => "entities",
        ParamType::File => "file",
        ParamType::Url => "url",
    }
}

fn need_word(need: &ParamNeed) -> &'static str {
    match need {
        ParamNeed::Required => "required",
        ParamNeed::Optional => "optional",
        ParamNeed::Defaulted(_) => "defaulted",
    }
}

/// One parameter as a row: its flag, type, need and label.
#[must_use]
pub fn param_row(param: &ParamDecl) -> Value {
    json!({
        "flag": format!("--{}", param.name.as_str().replace('_', "-")),
        "name": param.name,
        "type": type_word(&param.ty),
        "need": need_word(&param.need),
        "label": param.label,
    })
}

/// One action as a row, for `--list` and `describe`.
pub fn action_row(app: &Manifest, action: &ActionDecl) -> Value {
    json!({
        "action": short_name(app, action),
        "name": action.name,
        "label": action.label,
        "effect": action.effect,
        "on": action.on,
        "undo": action.undo,
        "dry_run": action.dry_run,
        "reach": action.reach,
        "params": action.params.iter().map(param_row).collect::<Vec<_>>(),
    })
}

/// What `describe` prints as JSON.
#[must_use]
pub fn described(app: &Manifest, action: &ActionDecl) -> Value {
    let mut row = action_row(app, action);
    if let Value::Object(map) = &mut row {
        map.insert("vocab".into(), json!(action_vocab::IntentsVocab::CURRENT));
        map.insert("app".into(), json!(slug(&app.app)));
        map.insert("schema".into(), json_schema(action));
    }
    row
}
