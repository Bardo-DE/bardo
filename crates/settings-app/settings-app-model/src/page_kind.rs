//! Every page the app knows, resolved once from the schemas' `Page` where the catalogue builds a
//! `PageModel`. Nothing else asks "is this the Wi-Fi page": it matches on the kind.

use crate::accounts::ACCOUNTS_SETUP_SLUG;
use crate::assistant::ASSISTANT_SLUG;
use crate::bluetooth::BLUETOOTH_SLUG;
use crate::displays::DISPLAYS_SLUG;
use crate::extensions::EXTENSIONS_SLUG;
use crate::page::PageSlug;
use crate::updates::SOFTWARE_UPDATE_NAME;
use crate::wallpaper::WALLPAPER_SLUG;
use crate::wifi::WIFI_SLUG;
use settings_types::schema::Page;

/// What a page is: one of the UI kit's fixed pages, or one of the pages the catalogue declares
/// itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageKind {
    Appearance,
    Dock,
    MouseAndGestures,
    KeyboardAndShortcuts,
    Notifications,
    Spaces,
    Accounts,
    Privacy,
    Power,
    SoftwareUpdate,
    Wallpaper,
    Wifi,
    Bluetooth,
    Displays,
    Extensions,
    Assistant,
}

impl PageKind {
    /// Every kind, for tests that walk them.
    #[cfg(test)]
    pub(crate) const ALL: [PageKind; 16] = [
        PageKind::Appearance,
        PageKind::Dock,
        PageKind::MouseAndGestures,
        PageKind::KeyboardAndShortcuts,
        PageKind::Notifications,
        PageKind::Spaces,
        PageKind::Accounts,
        PageKind::Privacy,
        PageKind::Power,
        PageKind::SoftwareUpdate,
        PageKind::Wallpaper,
        PageKind::Wifi,
        PageKind::Bluetooth,
        PageKind::Displays,
        PageKind::Extensions,
        PageKind::Assistant,
    ];

    /// The kind of `page`: the one place a page is told apart from the others. A page that is
    /// not one of the app's own, such as one a schema names that no build has declared, has none.
    #[must_use]
    pub fn of(page: &Page) -> Option<PageKind> {
        match page {
            Page::Appearance => Some(PageKind::Appearance),
            Page::Dock => Some(PageKind::Dock),
            Page::MouseAndGestures => Some(PageKind::MouseAndGestures),
            Page::KeyboardAndShortcuts => Some(PageKind::KeyboardAndShortcuts),
            Page::Notifications => Some(PageKind::Notifications),
            Page::Spaces => Some(PageKind::Spaces),
            Page::Accounts => Some(PageKind::Accounts),
            Page::Privacy => Some(PageKind::Privacy),
            Page::Power => Some(PageKind::Power),
            Page::App(id) => PageKind::declared(id),
        }
    }

    fn declared(id: &str) -> Option<PageKind> {
        match id {
            SOFTWARE_UPDATE_NAME => Some(PageKind::SoftwareUpdate),
            WALLPAPER_SLUG => Some(PageKind::Wallpaper),
            WIFI_SLUG => Some(PageKind::Wifi),
            BLUETOOTH_SLUG => Some(PageKind::Bluetooth),
            DISPLAYS_SLUG => Some(PageKind::Displays),
            EXTENSIONS_SLUG => Some(PageKind::Extensions),
            ASSISTANT_SLUG => Some(PageKind::Assistant),
            _ => None,
        }
    }

    /// Whether `slug` names the first-run step "Sign in to your accounts".
    #[must_use]
    pub fn is_accounts_setup(slug: &PageSlug) -> bool {
        slug.0 == ACCOUNTS_SETUP_SLUG
    }
}

#[cfg(test)]
mod tests {
    use super::PageKind;
    use crate::accounts::ModuleId;
    use settings_types::schema::Page;

    #[test]
    fn a_page_no_build_declares_has_no_kind() {
        assert_eq!(PageKind::of(&Page::App("zed".to_owned())), None);
        assert_eq!(PageKind::of(&crate::wifi_page()), Some(PageKind::Wifi));
    }

    #[test]
    fn the_pages_that_read_a_daemon_name_it() {
        assert_eq!(PageKind::Accounts.traits().modules, ModuleId::ALL);
        assert_eq!(PageKind::Spaces.traits().modules, [ModuleId::Accountd]);
    }

    #[test]
    fn a_page_that_reads_files_only_starts_nothing() {
        for kind in [
            PageKind::Appearance,
            PageKind::Dock,
            PageKind::MouseAndGestures,
            PageKind::KeyboardAndShortcuts,
            PageKind::Notifications,
            PageKind::Privacy,
            PageKind::Power,
        ] {
            assert!(kind.traits().modules.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn every_daemon_settings_app_reads_is_named_by_some_page() {
        for module in ModuleId::ALL {
            assert!(
                PageKind::ALL
                    .iter()
                    .any(|kind| kind.traits().modules.contains(&module)),
                "{module:?}"
            );
        }
    }

    #[test]
    fn a_page_names_a_daemon_once() {
        for kind in PageKind::ALL {
            let mut seen = kind.traits().modules.to_vec();
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), kind.traits().modules.len(), "{kind:?}");
        }
    }
}
