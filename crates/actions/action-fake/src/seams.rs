//! `FakeLink` over the two fake apps, and `FakeSeams` bundling every fake into the router's
//! `Seams`.

use crate::clock::FixedClock;
use crate::files::FakeFiles;
use crate::mail::FakeMail;
use crate::scripted::ScriptedConfirmer;
use crate::simple::{MemoryGrants, RecordingSink};
use account_core::AppName;
use action_core::LinkError;
use action_core::{
    AppRefusal, ContextSnapshot, Invocation, Outcome, Preview, SuggestAsk, UndoFault,
};
use action_manifest::Latency;
use action_provider::IntentProvider;
use action_router::{AppFault, AppLink, Seams};
use action_vocab::{EntityRef, UndoToken};
use provenance::{Actor, EntityId};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Whether a fake app answers `Perform`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answering {
    /// It answers.
    Normal,
    /// It never answers: the router times the call out.
    Silent,
    /// It is not there (not installed, or it does not start): the call is refused as unavailable.
    Absent,
    /// It is installed but not running: a lookup (search, preview, context) skips it, and an
    /// action starts it and is answered.
    Stopped,
}

/// Routes the router's calls to the fake apps by bus name.
#[derive(Debug)]
pub struct FakeLink {
    /// The mail app.
    pub mail: FakeMail,
    /// The files app.
    pub files: FakeFiles,
    /// The menu app, whose `menu.item.activate` classifies per call.
    pub menu: crate::menu::FakeMenu,
    /// Apps that do not answer `Perform` as usual: they time out, or are not there.
    pub answering: Mutex<BTreeMap<AppName, Answering>>,
    /// What the focused window shows, if a test set one: the fakes have no windows of their own.
    pub window: Mutex<Option<ContextSnapshot>>,
    /// Every invocation the router sent to `Perform`, in order.
    pub performed: Mutex<Vec<action_core::ActivatedInvocation>>,
}

impl FakeLink {
    /// The three apps, answering.
    pub fn new(mail: FakeMail, files: FakeFiles, menu: crate::menu::FakeMenu) -> Self {
        Self {
            mail,
            files,
            menu,
            answering: Mutex::new(BTreeMap::new()),
            window: Mutex::new(None),
            performed: Mutex::new(Vec::new()),
        }
    }

    /// Forgets what a case left in the apps and in the link itself: the mail, files and menu
    /// data, the apps made unreachable, the window and the invocations performed.
    pub fn clear(&self) {
        self.mail.clear();
        self.files.clear();
        self.menu.clear();
        if let Ok(mut answering) = self.answering.lock() {
            answering.clear();
        }
        if let Ok(mut window) = self.window.lock() {
            *window = None;
        }
        if let Ok(mut performed) = self.performed.lock() {
            performed.clear();
        }
    }

    /// Everything the fake apps list, mail first and then files: what a window of an app shows.
    pub fn shown(&self) -> Vec<action_vocab::EntityRef> {
        let mut all = self.mail.shown();
        all.extend(self.files.shown());
        all
    }

    /// Makes `snapshot` what the app's `Context` answers (until the next call to this).
    pub fn show_window(&self, snapshot: ContextSnapshot) {
        if let Ok(mut window) = self.window.lock() {
            *window = Some(snapshot);
        }
    }

    /// Makes `app` stop answering `Perform` (its calls time out), vanish (its calls are
    /// unavailable), or answer again.
    pub fn answer_from(&self, app: &AppName, answering: Answering) {
        if let Ok(mut all) = self.answering.lock() {
            match answering {
                Answering::Normal => all.remove(app),
                other => all.insert(app.clone(), other),
            };
        }
    }

    fn is_mail(&self, app: &AppName) -> bool {
        self.mail.manifest().manifest().app == *app
    }

    fn is_menu(&self, app: &AppName) -> bool {
        self.menu.manifest().manifest().app == *app
    }

    fn is_files(&self, app: &AppName) -> bool {
        self.files.manifest().manifest().app == *app
    }
}

impl AppLink for FakeLink {
    async fn perform(
        &self,
        app: &AppName,
        inv: Invocation,
        within: Latency,
    ) -> Result<Outcome, AppFault> {
        self.perform_activated(app, inv, None, within).await
    }

    async fn perform_activated(
        &self,
        app: &AppName,
        inv: Invocation,
        activation: Option<action_core::ActivationToken>,
        within: Latency,
    ) -> Result<Outcome, AppFault> {
        self.perform_classified(app, inv, activation, None, within)
            .await
    }

    async fn classify(
        &self,
        app: &AppName,
        inv: Invocation,
    ) -> Result<action_vocab::CallClass, action_vocab::ClassifyFault> {
        if !self.is_menu(app) {
            return Err(action_vocab::ClassifyFault::Unsupported);
        }
        self.menu.classify(inv).await.map_err(|refusal| {
            tracing::warn!(refusal = ?refusal, "the menu provider refused to classify");
            action_vocab::ClassifyFault::Refused
        })
    }

    async fn perform_classified(
        &self,
        app: &AppName,
        inv: Invocation,
        activation: Option<action_core::ActivationToken>,
        classified: Option<action_vocab::CallClass>,
        _within: Latency,
    ) -> Result<Outcome, AppFault> {
        if let Ok(mut seen) = self.performed.lock() {
            seen.push(action_core::ActivatedInvocation {
                invocation: inv.clone(),
                activation,
                classified: classified.clone(),
            });
        }
        let how = self
            .answering
            .lock()
            .ok()
            .and_then(|all| all.get(app).copied());
        match how {
            Some(Answering::Silent) => return Err(AppFault::TimedOut),
            Some(Answering::Absent) => return Err(AppFault::Unavailable),
            Some(Answering::Normal | Answering::Stopped) | None => {}
        }
        if self.is_mail(app) {
            self.mail.perform(inv).await.map_err(AppFault::Refused)
        } else if self.is_files(app) {
            self.files.perform(inv).await.map_err(AppFault::Refused)
        } else if self.is_menu(app) {
            self.menu
                .perform_classified(inv, None, classified)
                .await
                .map_err(AppFault::Refused)
        } else {
            Err(AppFault::Refused(AppRefusal::Unsupported))
        }
    }

    async fn dry_run(&self, app: &AppName, inv: Invocation) -> Result<Preview, AppRefusal> {
        if self.is_mail(app) {
            self.mail.dry_run(inv).await
        } else if self.is_files(app) {
            self.files.dry_run(inv).await
        } else {
            Err(AppRefusal::Unsupported)
        }
    }

    async fn undo(&self, app: &AppName, token: &UndoToken, actor: &Actor) -> Result<(), UndoFault> {
        if self.is_mail(app) {
            self.mail.undo(token.clone(), actor.clone()).await
        } else if self.is_files(app) {
            self.files.undo(token.clone(), actor.clone()).await
        } else {
            Err(UndoFault::AppUnavailable)
        }
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "the trait method is async; this implementation has nothing to await"
    )]
    async fn running(&self, app: &AppName) -> bool {
        let how = self
            .answering
            .lock()
            .ok()
            .and_then(|all| all.get(app).copied());
        !matches!(how, Some(Answering::Stopped | Answering::Absent))
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "the trait method is async; this implementation has nothing to await"
    )]
    async fn context(&self, app: &AppName) -> Result<ContextSnapshot, LinkError> {
        // The fakes have no windows of their own (ds answers context in a real app): a test
        // sets one with `show_window`.
        self.window
            .lock()
            .ok()
            .and_then(|window| window.clone())
            .filter(|snapshot| snapshot.app == *app)
            .ok_or(LinkError::Unavailable)
    }

    async fn preview(&self, app: &AppName, id: &EntityId) -> Result<Preview, LinkError> {
        if self.is_mail(app) {
            Ok(self.mail.preview(id).await)
        } else if self.is_files(app) {
            Ok(self.files.preview(id).await)
        } else {
            Err(LinkError::Unavailable)
        }
    }

    async fn suggest(&self, app: &AppName, ask: SuggestAsk) -> Result<Vec<EntityRef>, LinkError> {
        if self.is_mail(app) {
            Ok(self.mail.suggest(ask).await)
        } else if self.is_files(app) {
            Ok(self.files.suggest(ask).await)
        } else {
            Err(LinkError::Unavailable)
        }
    }
}

/// Every fake, public so a test reads what each recorded.
#[derive(Debug)]
pub struct FakeSeams {
    /// The apps.
    pub link: FakeLink,
    /// The sheet.
    pub confirmer: ScriptedConfirmer,
    /// The consent store.
    pub grants: MemoryGrants,
    /// The event log.
    pub sink: RecordingSink,
    /// The clock.
    pub clock: FixedClock,
}

impl Seams for FakeSeams {
    type Link = FakeLink;
    type Confirm = ScriptedConfirmer;
    type Grants = MemoryGrants;
    type Sink = RecordingSink;
    type Time = FixedClock;

    fn link(&self) -> &FakeLink {
        &self.link
    }
    fn confirmer(&self) -> &ScriptedConfirmer {
        &self.confirmer
    }
    fn grants(&self) -> &MemoryGrants {
        &self.grants
    }
    fn sink(&self) -> &RecordingSink {
        &self.sink
    }
    fn clock(&self) -> &FixedClock {
        &self.clock
    }
}
