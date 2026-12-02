//! Which apps may share the screen without asking, as an agent or a command line sees them: the
//! list, letting an app in and taking one back. The calls are the window's own
//! (`ScreenSharingLink`, and `allow_candidates` for which apps may be let in): there is one
//! policy for what an allowed app gets, and it is the link's.

use crate::accounts::absence_line;
use crate::answer::refusal;
use crate::limits::{SCREEN_SHARING_CHARS, many_lines, one_line};
use action_core::AppRefusal;
use settings_app_link::screen_sharing::ScreenSharingLink;
use settings_app_model::{
    APP_ID_MAX, OriginRule, ProgramBook, ProgramSubject, ScreenGrant, ShareLength, allow_candidates,
};
use std::path::PathBuf;
use std::sync::Arc;

/// The longest line of the list: an id and a name.
const LINE_CHARS: usize = 300;

/// The words that send a caller to the list when it names an app that cannot be used.
const SEE_LIST: &str = "run settings.screen_sharing.list to see which apps there are";

/// The portal's apps, and the desktop entries that name and find the ones that could be let in.
#[derive(Debug)]
pub struct ScreenSharing {
    link: Arc<dyn ScreenSharingLink>,
    application_dirs: Vec<PathBuf>,
    entry_rule: OriginRule,
}

/// What stands now: who may share, and who could be let in.
struct Standing {
    grants: Vec<ScreenGrant>,
    candidates: Vec<ProgramSubject>,
    book: ProgramBook,
}

impl ScreenSharing {
    /// The portal behind `link`; the installed apps are the desktop entries in `application_dirs`
    /// that `entry_rule` finds to be the system's.
    #[must_use]
    pub fn new(
        link: Arc<dyn ScreenSharingLink>,
        application_dirs: Vec<PathBuf>,
        entry_rule: OriginRule,
    ) -> ScreenSharing {
        ScreenSharing {
            link,
            application_dirs,
            entry_rule,
        }
    }

    async fn standing(&self) -> Result<Standing, AppRefusal> {
        let grants = self.link.list().await.map_err(|absence| {
            refusal(format!(
                "screen sharing cannot be listed: {}",
                absence_line(absence)
            ))
        })?;
        let dirs = self.application_dirs.clone();
        let rule = self.entry_rule.clone();
        let book =
            tokio::task::spawn_blocking(move || settings_app_files::scan_programs(&dirs, &rule))
                .await
                .map_err(|error| {
                    refusal(format!("the installed apps could not be read: {error}"))
                })?;
        let candidates = allow_candidates(&book, &grants);
        Ok(Standing {
            grants,
            candidates,
            book,
        })
    }

    /// The apps that may share without asking and the ones that could be let in, a line each.
    pub(crate) async fn list(&self) -> Result<String, AppRefusal> {
        let standing = self.standing().await?;
        let allowed: Vec<String> = standing
            .grants
            .iter()
            .map(|grant| {
                let length = match grant.length {
                    ShareLength::WhileRunning => "while it is open",
                    ShareLength::UntilRemoved => "until taken back",
                };
                format!("{}: {length}", describe(&standing.book, &grant.app))
            })
            .collect();
        let could: Vec<String> = standing
            .candidates
            .iter()
            .map(|app| describe(&standing.book, app))
            .collect();
        let text = format!(
            "Allowed to share the screen without asking:\n{}\nCould be allowed:\n{}",
            lines(&allowed),
            lines(&could)
        );
        Ok(many_lines(&text, SCREEN_SHARING_CHARS))
    }

    /// Lets `app` share every screen and use the keyboard and pointer without asking, when it is
    /// one of the apps that could be let in. The name it is said by is returned.
    pub(crate) async fn allow(&self, app: &str) -> Result<String, AppRefusal> {
        let subject = subject_of(app)?;
        let standing = self.standing().await?;
        let name = describe(&standing.book, &subject);
        if standing.grants.iter().any(|grant| grant.app == subject) {
            return Err(refusal(format!("{name} may already share the screen")));
        }
        if !standing.candidates.contains(&subject) {
            return Err(refusal(format!(
                "{} is not an app that can be allowed: {SEE_LIST}",
                one_line(app, LINE_CHARS)
            )));
        }
        self.link.allow(subject).await.map_err(refusal)?;
        Ok(name)
    }

    /// Takes `app` back, when it is one of the apps that may share. The name it is said by is
    /// returned.
    pub(crate) async fn revoke(&self, app: &str) -> Result<String, AppRefusal> {
        let subject = subject_of(app)?;
        let standing = self.standing().await?;
        let name = describe(&standing.book, &subject);
        if !standing.grants.iter().any(|grant| grant.app == subject) {
            return Err(refusal(format!(
                "{name} is not allowed to share the screen without asking: {SEE_LIST}"
            )));
        }
        self.link.revoke(subject).await.map_err(refusal)?;
        Ok(name)
    }

    /// Takes `app` back with no check of the list: what undoing an allow does.
    pub(crate) async fn take_back(&self, app: ProgramSubject) -> Result<(), String> {
        self.link.revoke(app).await
    }
}

/// The app a caller named, when the name could be an id the portal knows.
fn subject_of(app: &str) -> Result<ProgramSubject, AppRefusal> {
    if app.is_empty() || app.len() > APP_ID_MAX {
        return Err(refusal(format!("app must be an app id: {SEE_LIST}")));
    }
    Ok(ProgramSubject(app.to_owned()))
}

/// `app` by its id, and by its name when a system desktop entry gives it one.
fn describe(book: &ProgramBook, app: &ProgramSubject) -> String {
    let text = match book.look_of(app).name {
        Some(name) if name != app.0 => format!("{} ({name})", app.0),
        _ => app.0.clone(),
    };
    one_line(&text, LINE_CHARS)
}

/// `items` a line each, or `none`.
fn lines(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_owned()
    } else {
        items.join("\n")
    }
}
