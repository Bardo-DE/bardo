//! Each page's slug (design/22 section 9.3) and where the UI kit's page table puts it in the sidebar.

use crate::page_kind::PageKind;
use settings_types::schema::{Page, PageOrder, PageTable};

/// A page's stable name: what the sidebar keys on and `--page` takes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct PageSlug(pub String);

impl PageSlug {
    /// The slug of `page`; none for a page that is not one of the app's own.
    #[must_use]
    pub fn of(page: &Page) -> Option<PageSlug> {
        PageKind::of(page).map(|kind| PageSlug(kind.traits().slug.to_owned()))
    }
}

/// Where `page` sits in the sidebar, by the UI kit's page table: its declared order, or none when the
/// table declares it hidden or does not declare it.
pub(crate) fn sidebar_place(table: &PageTable, page: &Page) -> Option<PageOrder> {
    let decl = table.declared(page)?;
    table
        .sidebar()
        .any(|listed| listed.id == decl.id)
        .then_some(decl.order)
}

/// The sidebar order of two pages (what the order tests sort by).
#[cfg(test)]
pub(crate) fn sidebar_order(table: &PageTable, a: &Page, b: &Page) -> std::cmp::Ordering {
    sidebar_place(table, a).cmp(&sidebar_place(table, b))
}

#[cfg(test)]
mod tests {
    use super::{PageSlug, sidebar_order};
    use settings_types::schema::{Page, PageTable};

    #[test]
    fn pages_sort_in_the_documented_order() {
        let mut pages = vec![
            crate::displays_page(),
            crate::bluetooth_page(),
            crate::wifi_page(),
            Page::Power,
            Page::Accounts,
            Page::Privacy,
            Page::Spaces,
            Page::Notifications,
            Page::KeyboardAndShortcuts,
            Page::MouseAndGestures,
            Page::Dock,
            Page::declared("wallpaper"),
            crate::extensions_page(),
            Page::Appearance,
        ];
        let table = PageTable::built_in();
        pages.sort_by(|a, b| sidebar_order(&table, a, b));
        let slugs: Vec<String> = pages
            .iter()
            .filter_map(PageSlug::of)
            .map(|slug| slug.0)
            .collect();
        assert_eq!(
            slugs,
            [
                "wifi",
                "bluetooth",
                "notifications",
                "appearance",
                "extensions",
                "privacy",
                "dock",
                "displays",
                "wallpaper",
                "spaces",
                "power",
                "accounts",
                "keyboard_and_shortcuts",
                "mouse_and_gestures",
            ]
        );
    }
}
