//! `style.css`, the person's own stylesheet, as a settings document.

use serde::{Deserialize, Serialize};
use settings_store::{FileName, Format, SettingsDoc};
use ui_style::kit::UserStyle;

/// `style.css`: the person's own stylesheet, raw text, as the file `Store` loads, saves and
/// watches. A missing file is an empty style, and no text is refused at load.
///
/// The same document type is the app's file (`AppName("<app>")`) and the desktop-wide one
/// (`AppName::BARDO`). The library takes the text as a [`UserStyle`] value; this is the host's
/// side of it, so `.0` is what a surface draws.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StyleFile(pub UserStyle);

impl SettingsDoc for StyleFile {
    const FILE: FileName = FileName("style.css");
    const FORMAT: Format = Format::Css;
}
