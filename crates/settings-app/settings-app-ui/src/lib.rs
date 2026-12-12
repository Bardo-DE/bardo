//! The Settings window: a search field and the page list in a sidebar, the selected page on the
//! right, drawn only with the UI kit's components. Values are read and written through
//! `settings-app-files`; the programs' own watches apply them.

mod accounts;
mod advanced_view;
mod app;
mod assistant;
mod bluetooth;
mod controls;
mod copy;
mod displays;
mod dock_preview;
mod env;
mod extensions;
mod files;
mod hero_view;
mod hot_corners;
mod hover_strip;
mod icons;
mod key_row;
mod live;
mod marked;
mod marks;
mod page_body;
mod page_view;
mod person_card;
mod privacy;
mod reported;
mod screen_sharing;
mod section_view;
mod shortcuts;
mod sidebar;
mod spaces;
mod style_notes;
mod system;
mod updates;
mod view;
mod wifi;
mod window;

pub use app::App;
pub use env::{Env, Homes, Opening};
pub use marks::ProviderMarks;

/// The app's own layout stylesheet: tokens only. The hover strip's rules follow the layout's.
pub const STYLE: &str = concat!(
    include_str!("style.css"),
    "\n",
    include_str!("hover_strip.css")
);
