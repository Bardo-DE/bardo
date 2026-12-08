//! One row per kind of page: everything the model says about a kind that is not its identity.
//! Adding a page is one row here and one row in the window's look table.

use crate::accounts::ModuleId;
use crate::assistant::ASSISTANT_SLUG;
use crate::bluetooth::BLUETOOTH_SLUG;
use crate::displays::DISPLAYS_SLUG;
use crate::extensions::EXTENSIONS_SLUG;
use crate::page_kind::PageKind;
use crate::sidebar_group::SidebarGroup;
use crate::updates::SOFTWARE_UPDATE_SLUG;
use crate::wallpaper::WALLPAPER_SLUG;
use crate::wifi::WIFI_SLUG;

/// A block of a page that is not in any file: the window mounts the pane of this name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LivePane {
    /// accountd's Accounts pane.
    Accounts,
    /// The programs and the powers the compositor lists for them.
    Privacy,
    /// The apps the screen-sharing portal lets share the screen without asking again.
    ScreenSharing,
    /// The desktop-wide Spaces accountd keeps.
    Spaces,
    /// The desktop's shortcuts, grouped, each with its chord and who set it.
    Shortcuts,
    /// The update service's page.
    SoftwareUpdate,
    /// The Wi-Fi switch, the network this computer is on and the ones in range.
    Wifi,
    /// The Bluetooth switch and the devices.
    Bluetooth,
    /// Each display's resolution, refresh rate, rotation and place.
    Displays,
    /// The installed Extensions, grouped by what they provide.
    Extensions,
    /// Which of the installed assistants the person talks to.
    AssistantAgent,
    /// The strip at the top of the Dock page: a few tiles on a pill at the size the page sets.
    DockPreview,
}

/// How a page lays out its sections and its live panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Its sections as the schemas gave them.
    Sections,
    /// The panes, then the sections.
    Before(&'static [LivePane]),
    /// The sections, then the panes.
    After(&'static [LivePane]),
    /// The pane and nothing else.
    Only(LivePane),
    /// The sections, with the style notes after the one that holds the styles switch.
    Styles,
}

/// What the model says about one kind of page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageTraits {
    /// The page's stable name.
    pub slug: &'static str,
    /// The sidebar group the page sits in.
    pub group: SidebarGroup,
    /// The page's place inside its group.
    pub place: u8,
    /// Whether the page opens with a hero: its tile, its name and one sentence.
    pub hero: bool,
    /// The daemons the page reads while it is shown, each once. Privacy reads none: the
    /// compositor publishes the rows, and Settings looks for it and never starts it.
    pub modules: &'static [ModuleId],
    /// What the page draws.
    pub body: Body,
}

impl PageTraits {
    /// The group and the place inside it: the order the sidebar draws.
    #[must_use]
    pub fn slot(&self) -> (SidebarGroup, u8) {
        (self.group, self.place)
    }

    const fn row(slug: &'static str, group: SidebarGroup, place: u8) -> PageTraits {
        PageTraits {
            slug,
            group,
            place,
            hero: false,
            modules: &[],
            body: Body::Sections,
        }
    }

    const fn with_hero(mut self) -> PageTraits {
        self.hero = true;
        self
    }

    const fn reading(mut self, modules: &'static [ModuleId]) -> PageTraits {
        self.modules = modules;
        self
    }

    const fn drawing(mut self, body: Body) -> PageTraits {
        self.body = body;
        self
    }
}

/// The two daemons the Accounts pane lists accounts from, in the order it lists them.
const ACCOUNT_MODULES: &[ModuleId] = &[ModuleId::Accountd, ModuleId::Syncd];

/// accountd, which keeps the Spaces registry.
const ACCOUNTD: &[ModuleId] = &[ModuleId::Accountd];

impl PageKind {
    /// The page's row. The match names every kind, so a new page cannot be added without
    /// deciding each of its traits.
    #[must_use]
    pub fn traits(self) -> PageTraits {
        use Body::{After, Before, Only, Styles};
        use LivePane as P;
        use SidebarGroup::{Accounts, Alerts, Connection, Desktop, Input, Look, System};
        let row = PageTraits::row;
        match self {
            PageKind::Wifi => row(WIFI_SLUG, Connection, 0).drawing(Only(P::Wifi)),
            PageKind::Bluetooth => row(BLUETOOTH_SLUG, Connection, 1).drawing(Only(P::Bluetooth)),
            PageKind::Notifications => row("notifications", Alerts, 0),
            PageKind::Appearance => row("appearance", Look, 0).drawing(Styles),
            PageKind::Extensions => row(EXTENSIONS_SLUG, Look, 1).drawing(Only(P::Extensions)),
            PageKind::Assistant => {
                row(ASSISTANT_SLUG, Look, 2).drawing(Before(&[P::AssistantAgent]))
            }
            PageKind::Privacy => row("privacy", Look, 3)
                .with_hero()
                .drawing(Before(&[P::Privacy, P::ScreenSharing])),
            PageKind::Dock => row("dock", Desktop, 0).drawing(Before(&[P::DockPreview])),
            PageKind::Displays => row(DISPLAYS_SLUG, Desktop, 1).drawing(Only(P::Displays)),
            PageKind::Wallpaper => row(WALLPAPER_SLUG, Desktop, 2),
            PageKind::Spaces => row("spaces", Desktop, 3)
                .reading(ACCOUNTD)
                .drawing(Before(&[P::Spaces])),
            PageKind::Power => row("power", System, 0),
            PageKind::SoftwareUpdate => {
                row(SOFTWARE_UPDATE_SLUG, System, 1).drawing(Only(P::SoftwareUpdate))
            }
            PageKind::Accounts => row("accounts", Accounts, 0)
                .with_hero()
                .reading(ACCOUNT_MODULES)
                .drawing(Before(&[P::Accounts])),
            PageKind::KeyboardAndShortcuts => {
                row("keyboard_and_shortcuts", Input, 0).drawing(After(&[P::Shortcuts]))
            }
            PageKind::MouseAndGestures => row("mouse_and_gestures", Input, 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Body, LivePane};
    use crate::page_kind::PageKind;

    #[test]
    fn only_the_overview_pages_open_with_a_hero() {
        for kind in PageKind::ALL {
            let overview = matches!(kind, PageKind::Privacy | PageKind::Accounts);
            assert_eq!(kind.traits().hero, overview, "{kind:?}");
        }
    }

    #[test]
    fn a_live_page_draws_its_pane_and_a_file_page_draws_sections() {
        assert_eq!(PageKind::Wifi.traits().body, Body::Only(LivePane::Wifi));
        assert_eq!(
            PageKind::Dock.traits().body,
            Body::Before(&[LivePane::DockPreview])
        );
        assert_eq!(PageKind::Power.traits().body, Body::Sections);
    }
}
