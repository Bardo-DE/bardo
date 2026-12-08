//! Test fakes for the actions service: the fixture manifests of a mail, a files and a menu app and
//! in-memory providers behind them (`FakeMail`, `FakeFiles`, `FakeMenu`, with real undo tokens), a
//! scripted confirmer, a fixed clock, a recording sink, an in-memory consent store, and
//! `fake_router` over all of them. Test code only: nothing in a daemon links this crate.

mod clock;
mod files;
mod grant_contract;
mod labels;
mod mail;
mod menu;
mod router;
mod scripted;
mod seams;
mod simple;

pub use clock::FixedClock;
pub use files::FakeFiles;
pub use grant_contract::{check_grant_file_contract, contract_grant, contract_standing};
pub use mail::{FakeMail, MailContact, MailThread, SentMail};
pub use menu::{FakeMenu, MenuItem, MenuPerform};
pub use router::{
    FILES_MANIFEST, FakeError, MAIL_MANIFEST, MENU_MANIFEST, fake_router, files_manifest,
    install_menu, mail_manifest, menu_manifest, registry,
};
pub use scripted::ScriptedConfirmer;
pub use seams::{Answering, FakeLink, FakeSeams};
pub use simple::{MemoryGrants, RecordingSink, RuleTexts};
