//! A link from another page to one account in the Accounts pane: the page switches and the pane
//! opens that account when it has read its rows.

use dioxus::prelude::*;
use settings_app_model::{AccountTarget, AccountsInput, AccountsPane, PageSlug};
use settings_types::schema::Page;

/// The pane's input for `target`: an account unknown to the pane gives the list.
pub(crate) fn input(target: AccountTarget, pane: &AccountsPane) -> AccountsInput {
    let key = match target {
        AccountTarget::List => None,
        AccountTarget::Detail(segment) => pane.key_of(&segment),
    };
    key.map_or(AccountsInput::Back, AccountsInput::Open)
}

/// The window's means of showing an account: provided by the root, used by the pane itself.
#[derive(Clone, Copy)]
pub(crate) struct AccountLink {
    page: Signal<PageSlug>,
    query: Signal<String>,
    wanted: Signal<Option<AccountTarget>>,
}

impl AccountLink {
    /// Makes the link over the window's page and search signals; call it once, in the root.
    pub fn provide(page: Signal<PageSlug>, query: Signal<String>) -> AccountLink {
        let wanted = use_signal(|| None);
        use_context_provider(|| AccountLink {
            page,
            query,
            wanted,
        })
    }

    /// Shows the Accounts page as an outside request asks.
    pub fn open_target(self, target: AccountTarget) {
        self.show(target);
    }

    fn show(mut self, wanted: AccountTarget) {
        self.query.set(String::new());
        self.wanted.set(Some(wanted));
        if let Some(slug) = PageSlug::of(&Page::Accounts) {
            self.page.set(slug);
        }
    }

    /// The account the pane is to open, if a link asked for one.
    pub fn wanted(self) -> Option<AccountTarget> {
        (self.wanted)()
    }

    /// The pane has dealt with the request.
    pub fn clear(mut self) {
        self.wanted.set(None);
    }
}
