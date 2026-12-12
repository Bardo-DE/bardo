//! The Spaces bar as markup: collapsed, a row of names with the current one marked and one that
//! could take a drop; expanded, thumbnails with one picture, the current one and the one a drag is
//! over; the plus lit by a drag; and the Spaces over their backdrops (one with a picture on it).
//! Each lints clean and uses only `ds-` classes the stylesheet styles.

use crate::support::specimens::Specimen;

use dioxus::prelude::*;
use shell_kit::spaces_bar::{BarSpaceKey, SpaceTile, SpacesBar};
use ui_components::assembly::ds::Inject;
use ui_components::prelude::*;

/// Three Spaces, the second on show and the third able to take a drop.
fn bar_spaces() -> Vec<SpaceTile> {
    vec![
        SpaceTile::new(BarSpaceKey("1".to_owned()), "Desktop 1"),
        SpaceTile::new(BarSpaceKey("2".to_owned()), "Desktop 2").current(true),
        SpaceTile::new(BarSpaceKey("3".to_owned()), "Desktop 3").in_drag(DropState::Accepts),
    ]
}

/// Two Spaces: the one on show has a picture, the other has a drag over it and none.
fn bar_thumbnails() -> Vec<SpaceTile> {
    vec![
        SpaceTile::new(BarSpaceKey("1".to_owned()), "Desktop 1")
            .current(true)
            .thumbnail(ImageSource("data:image/png;base64,AAAA".to_owned())),
        SpaceTile::new(BarSpaceKey("2".to_owned()), "Desktop 2").in_drag(DropState::Target),
    ]
}

/// Two Spaces over a backdrop: the first with a picture on it, the second the backdrop alone.
fn bar_backdrops() -> Vec<SpaceTile> {
    let wall = ImageSource("data:image/png;base64,BBBB".to_owned());
    vec![
        SpaceTile::new(BarSpaceKey("1".to_owned()), "Desktop 1")
            .current(true)
            .backdrop(wall.clone())
            .thumbnail(ImageSource("data:image/png;base64,AAAA".to_owned())),
        SpaceTile::new(BarSpaceKey("2".to_owned()), "Desktop 2").backdrop(wall),
    ]
}

fn root(body: Element) -> Element {
    rsx! {
        Ds { appearance: Appearance::default(), material: Material::Popover, stylesheet: Inject::Host,
            {body}
        }
    }
}

fn collapsed() -> Element {
    root(rsx! {
        SpacesBar { label: "Spaces", spaces: bar_spaces(), shown: true, on_pick: |_| {} }
    })
}

fn expanded() -> Element {
    root(rsx! {
        SpacesBar { label: "Spaces", spaces: bar_thumbnails(), shown: true, expanded: Some(true), on_pick: |_| {} }
    })
}

fn plus_lit() -> Element {
    root(rsx! {
        SpacesBar { label: "Spaces", spaces: bar_backdrops(), shown: true, expanded: Some(true), add_drop: DropState::Target, on_add: |()| {}, on_pick: |_| {} }
    })
}

fn backdrops() -> Element {
    root(rsx! {
        SpacesBar { label: "Spaces", spaces: bar_backdrops(), shown: true, expanded: Some(true), on_pick: |_| {} }
    })
}

/// A specimen: its name and how it is made.
type Case = (&'static str, fn() -> Element);

const SPECIMENS: &[Case] = &[
    ("collapsed", collapsed),
    ("expanded", expanded),
    ("plus-lit", plus_lit),
    ("backdrops", backdrops),
];

fn render(make: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(make);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

pub(crate) fn specimens() -> Vec<Specimen> {
    SPECIMENS
        .iter()
        .map(|(name, make)| Specimen::of(&format!("spaces_bar/{name}.html"), render(*make)))
        .collect()
}
