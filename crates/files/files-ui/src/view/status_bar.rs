//! Status bar: the thin row along the bottom of a window's content (Finder's "12 items, 40 GB
//! available").
//!
//! A leading slot, a centred line of text in the secondary ink, a trailing slot, and a hairline on
//! top. The words are the app's (`words::status_words`); a bottom bar is for small status, never
//! for anything critical (design/27 section 5.10).
//!
//! Markup: `div.files-status-bar[role=status]` of `span.files-status-bar-leading`,
//! `span.files-status-bar-text` and `span.files-status-bar-trailing`. The two slots are always
//! present, so the text stays centred when only one of them is used.

use dioxus::prelude::*;
use ui_components::root::common::Common;

/// A status bar showing `text`, with `leading` before it and `trailing` after it (a zoom
/// slider, a view switch).
#[component]
pub(super) fn StatusBar(
    text: String,
    #[props(default)] leading: Option<Element>,
    #[props(default)] trailing: Option<Element>,
    #[props(default)] common: Common,
) -> Element {
    let mounted = common.clone();
    let data = common.data_attributes();
    rsx! {
        div {
            id: common.id.clone(),
            class: common.class("files-status-bar"),
            role: "status",
            "aria-label": common.aria_label.clone(),
            onmounted: move |event| mounted.mounted(event),
            ..data,
            span { class: "files-status-bar-leading",
                if let Some(leading) = leading {
                    {leading}
                }
            }
            span { class: "files-status-bar-text", "{text}" }
            span { class: "files-status-bar-trailing",
                if let Some(trailing) = trailing {
                    {trailing}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StatusBar;
    use dioxus::prelude::*;

    fn render(make: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(make);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn text_only() -> Element {
        rsx! {
            StatusBar { text: "12 items, 40 GB available" }
        }
    }

    fn with_slots() -> Element {
        rsx! {
            StatusBar {
                text: "1 item",
                leading: rsx! {
                    span { id: "before", "Trash" }
                },
                trailing: rsx! {
                    span { id: "after", "Zoom" }
                },
            }
        }
    }

    #[test]
    fn the_text_sits_between_two_slots_that_are_there_when_empty() {
        let page = render(text_only);
        assert!(page.contains("role=\"status\""), "{page}");
        assert!(page.contains("12 items, 40 GB available"), "{page}");
        let parts: Vec<usize> = [
            "files-status-bar-leading",
            "files-status-bar-text",
            "files-status-bar-trailing",
        ]
        .iter()
        .map(|class| page.find(class).unwrap_or(usize::MAX))
        .collect();
        assert!(
            parts[0] < parts[1] && parts[1] < parts[2] && parts[2] < usize::MAX,
            "{parts:?} in {page}"
        );
    }

    #[test]
    fn a_slot_holds_what_the_app_puts_in_it() {
        let page = render(with_slots);
        assert!(page.contains("1 item<"), "{page}");
        let before = page.find("id=\"before\"").expect("the leading slot");
        let text = page.find("files-status-bar-text").expect("the text");
        let after = page.find("id=\"after\"").expect("the trailing slot");
        assert!(before < text && text < after, "{page}");
    }
}
