//! The Assistant page's choice of assistant: a pop-up button over the assistants installed, the
//! stored choice (`assistant.agent`) picked. Without one stored, the first is the one in use.

use crate::copy::absence::{Subject, absence as absence_words};
use crate::copy::assistant::{ASSISTANT, NO_ASSISTANTS, NOT_INSTALLED, TALK_TO, TALK_TO_NOTE};
use crate::files::{Edit, Files, value_of};
use crate::key_row::row_id;
use crate::live::use_live;
use dioxus::prelude::*;
use settings_app_client::Client;
#[cfg_attr(
    test,
    expect(
        redundant_imports,
        reason = "the library build has no `toml` of its own; only the test build, which has it as a dev-dependency, finds this import redundant"
    )
)]
use settings_app_model::external::toml;
use settings_app_model::{AGENT_KEY, AgentChoice, AgentsState, KeyEntry, PageModel, chosen_agent};
use ui_components::components::content::label::LabelRole;
use ui_components::components::fields::field_row::{FieldGroup, FieldRow};
use ui_components::components::menus::pop_up_button::PopUpButton;
use ui_components::prelude::*;
use ui_components::style::tokens::control_size::ControlSize;

/// The page's key that holds the choice.
fn agent_entry(page: &PageModel) -> Option<&KeyEntry> {
    page.sections
        .iter()
        .chain(&page.advanced)
        .flat_map(|section| &section.keys)
        .find(|entry| entry.spec.path.0 == AGENT_KEY)
}

/// The assistants installed, with the one in use chosen; or the sentence that says there are none
/// or why the list is not there.
#[component]
pub(crate) fn AssistantAgentPane(
    page: PageModel,
    files: Signal<Files>,
    onedit: EventHandler<Edit>,
) -> Element {
    let agents = use_live(Client::assistant);
    let Some(entry) = agent_entry(&page).cloned() else {
        return rsx! {};
    };
    let stored = value_of(&files(), &entry)
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let state = agents.state;
    let body = match state() {
        AgentsState::Looking => return rsx! {},
        AgentsState::Unavailable(absence) => rsx! {
            Label { text: absence_words(Subject::Assistant, absence), role: LabelRole::Secondary }
        },
        AgentsState::Ready(list) if list.is_empty() => rsx! {
            Label { text: NO_ASSISTANTS, role: LabelRole::Secondary }
        },
        AgentsState::Ready(list) => {
            let pick = EventHandler::new(move |id: String| {
                onedit.call(Edit {
                    entry: entry.clone(),
                    value: toml::Value::String(id),
                });
            });
            rsx! { Choice { list, stored, pick } }
        }
    };
    rsx! {
        div { class: "assistant-agent", "data-assistant": "agents",
            FieldGroup { title: Some(ASSISTANT.to_owned()),
                FieldRow {
                    label: TextLine::from(TALK_TO.to_owned()),
                    help: Some(TextLine::from(TALK_TO_NOTE.to_owned())),
                    common: Common { id: Some(row_id("assistant", "agent")), ..Common::default() },
                    {body}
                }
            }
        }
    }
}

/// The pop-up button: each assistant by name; a stored one that is not installed any more is
/// kept, greyed, and stays shown until another is picked.
#[component]
fn Choice(list: Vec<AgentChoice>, stored: String, pick: EventHandler<String>) -> Element {
    let shown = chosen_agent(&list, &stored).map(|agent| agent.id.clone());
    let gone = (shown.is_none() && !stored.is_empty()).then(|| {
        [
            MenuItem::new(stored.clone(), stored.clone()).with_availability(Availability::Disabled),
            MenuItem::Info {
                title: NOT_INSTALLED.to_owned(),
                detail: None,
            },
        ]
    });
    let items: Vec<MenuItem<String>> = list
        .iter()
        .map(|agent| MenuItem::new(agent.id.clone(), agent.name.clone()))
        .chain(gone.into_iter().flatten())
        .collect();
    let value = shown.or_else(|| Some(stored).filter(|id| !id.is_empty()));
    rsx! {
        PopUpButton::<String> {
            items,
            value,
            size: ControlSize::Small,
            onpick: move |id| pick.call(id),
        }
    }
}
