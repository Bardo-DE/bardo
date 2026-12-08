//! The sheet before a Space is removed.

use crate::copy::spaces::{REMOVAL_BODY, removal_title};
use dioxus::prelude::*;
use settings_app_model::RemovalAsk;
use ui_components::components::content::label::{LabelRole, LabelStyle};
use ui_components::components::controls::button_model::Answers;
use ui_components::components::overlays::sheet_width::SheetWidth;
use ui_components::prelude::*;

/// What the sheet reports.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct SheetHandlers {
    /// Remove was pressed.
    pub confirm: EventHandler<()>,
    /// Cancel was pressed, or Escape.
    pub cancel: EventHandler<()>,
}

/// The sheet over `ask`: the title and the question, and Remove and Cancel.
#[component]
pub(super) fn RemovalSheetView(ask: RemovalAsk, on: SheetHandlers) -> Element {
    rsx! {
        Sheet {
            label: removal_title(&ask.name),
            width: SheetWidth::Narrow,
            onclose: move |()| on.cancel.call(()),
            on_return: move |()| on.confirm.call(()),
            common: Common { id: Some("remove-space".to_owned()), ..Common::default() },
            div { class: "space-sheet", "data-space-sheet": "remove",
                Label { text: removal_title(&ask.name), role: LabelRole::Primary, style: LabelStyle::Headline }
                Label { text: REMOVAL_BODY, role: LabelRole::Secondary }
                div { class: "space-sheet-buttons",
                    Button {
                        label: crate::copy::common::CANCEL,
                        answers: Answers::Escape,
                        onclick: move |_| on.cancel.call(()),
                    }
                    Button {
                        label: crate::copy::common::REMOVE,
                        destructive: true,
                        answers: Answers::Return,
                        onclick: move |_| on.confirm.call(()),
                    }
                }
            }
        }
    }
}
