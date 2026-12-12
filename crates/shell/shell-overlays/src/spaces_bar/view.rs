//! The bar's render: one transparent viewport root holding, under the menu bar's height, Bardo's
//! `SpacesBar` with the output's Spaces (the one on show marked, a picture on each that has
//! one, over the output's wallpaper) and the plus. The UI kit's bar plays its own drop-in and lift;
//! [`super::io`] follows the link, writes the clicks and publishes where the cards and the plus
//! lie; this file only draws.

use dioxus::prelude::*;
use layer_shell_types::OutputInfo;
use shell_kit::spaces_bar::{BarSpaceKey, SpacesBar};
use shell_model::apps::AppsService;
use ui_components::prelude::*;

use super::io::use_bar;
use super::layer::BAR_ID;
use shell_ui_kit::hooks::{use_service, use_unmap_on_hidden};
use shell_ui_kit::links::SpacesBarLink;
use shell_ui_kit::root::SurfaceRoot;

pub(super) fn spaces_bar(output: OutputInfo) -> Element {
    rsx! {
        SurfaceRoot {
            output: output.clone(),
            material: Material::Sheet,
            chrome: Some(RootChrome::Transparent),
            extent: RootExtent::Viewport,
            SpacesStrip { output }
        }
    }
}

/// The strip itself, inside the root: the UI kit's bar reads the motion level the root provides.
#[component]
fn SpacesStrip(output: OutputInfo) -> Element {
    let link = use_context::<SpacesBarLink>();
    let bar = use_bar(&link, &output);
    let apps = use_service::<AppsService>();
    let on_hidden = use_unmap_on_hidden();
    let tiles = use_memo({
        let bar = bar.clone();
        move || bar.tiles(&apps())
    });
    let (by_pick, by_add) = (bar.clone(), bar.clone());
    let on_layout = bar.on_layout;
    let add_drop = bar.add_drop();
    rsx! {
        div {
            style: "padding-top:var(--shell-bar-h);",
            SpacesBar {
                label: "Spaces",
                spaces: tiles(),
                shown: bar.shown(),
                expanded: Some(true),
                add_drop,
                on_layout,
                on_pick: move |key: BarSpaceKey| by_pick.switch(&key),
                on_add: move |()| by_add.add(),
                on_hidden: move |()| on_hidden.call(()),
                common: Common {
                    id: Some(BAR_ID.to_owned()),
                    ..Common::default()
                },
            }
        }
    }
}
