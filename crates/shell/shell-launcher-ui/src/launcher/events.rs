//! What the panel does on its inputs: an opening (reset, first query, `open_latency_ms`), a
//! keystroke in the field (a new generation, filtered while Tab's filter holds), a key the
//! palette leaves alone (the keyboard machine), a pick (activation, then close; a "Show More"
//! line opens its section) and a dismissal.
//!
//! The pane keys: the preview pane's machine (`preview::keys::step_preview`) fed
//! from the palette's field, row chords run from the results
//! (`action_for_key`), and Enter on the pane's focused control.
//!
//! The field keeps the keyboard: the pane's focus is the machine's `focus: Some(n)`, drawn by
//! The UI kit's `PreviewPane` as `focused`. Keys reach the machine through the UI kit's key claim:
//! [`PanelCtx::claim`] hears every key before the palette with the caret's place, and takes Space
//! while browsing, → at the field's end (not on an emoji cell, where ← and → are the grid's:
//! `claim_keys.rs`), and the pane's own keys, so the field never types that Space nor moves its
//! caret. The keys the palette leaves (Tab's filter, ⌘K, Up and Down
//! having moved the selection) come after it, to [`PanelCtx::field_key`].
//!
//! The assistant mode: the field is a prompt, the rows are the assistant's (what to send,
//! its question, its plan and the conversation, newest first) and the selected row's whole words
//! are the pane.
//!
//! The mode is the opening's (`LauncherOpening::mode`): the summon opens it, the double tap
//! switches it in place. These are the handlers that belong to it: the keys it reads before the
//! palette does, the switch of mode in place, and the search that follows the conversation.

use crate::launcher::activate::AfterEffect;
use crate::launcher::activate::LauncherEffect;
use crate::launcher::activate::LauncherProviders;
use crate::launcher::activate::effect_of;
use crate::launcher::activate::file_results;
use crate::launcher::activate::with_results;
use crate::launcher::claim_keys::KeyPlace;
use crate::launcher::claim_keys::pane_key;
use crate::launcher::entries::RowRef;
use crate::launcher::follow::use_follow_visibility;
use crate::launcher::follow::use_shown;
use crate::launcher::groups::fresh;
use crate::launcher::keymap::AssistantKey;
use crate::launcher::keymap::assistant_key;
use crate::launcher::keymap::launcher_key;
use crate::launcher::keys::ActionsMenu;
use crate::launcher::keys::Filter;
use crate::launcher::keys::LauncherKey;
use crate::launcher::keys::LauncherOut;
use crate::launcher::keys::LauncherState;
use crate::launcher::keys::behind_menu;
use crate::launcher::keys::next_filter;
use crate::launcher::keys::previous_filter;
use crate::launcher::keys::step;
use crate::launcher::pane_session::PaneSession;
use crate::launcher::pane_session::next_in_ring;
use crate::launcher::pane_session::ring_for;
use crate::launcher::picking::Picking;
use crate::launcher::preview::keys::Caret;
use crate::launcher::preview::keys::PreviewKey;
use crate::launcher::preview::keys::PreviewOut;
use crate::launcher::preview::keys::PreviewState;
use crate::launcher::preview::keys::step_preview;
use crate::launcher::run::EffectFrom;
use crate::launcher::run::run_effect;
use crate::launcher::session::Session;
use crate::launcher::session::filter_for;
use crate::launcher::view::Expanded;
use crate::launcher::view::Layout;
use crate::launcher::view::View;
use crate::launcher::view::toggled;
use crate::launcher::view::view;
use dioxus::prelude::*;
use layer_shell_hooks::SurfaceHandle;
use layer_shell_types::OutputId;
use shell_launcher::Choice;
use shell_launcher::Item;
use shell_launcher::ItemKey;
use shell_launcher::LauncherMode;
use shell_launcher::OwnAction;
use shell_launcher::Preview;
use shell_launcher::action_for_key;
use shell_launcher::preview_for;
use shell_model::assistant::AssistantCommand;
use shell_model::assistant::Summon;
use shell_model::results::Results;
use shell_model::results::SearchCommand;
use shell_ui_kit::hooks::use_link;
use shell_ui_kit::hooks::use_service;
use shell_ui_kit::hooks::use_services;
use shell_ui_kit::links::ActionLink;
use shell_ui_kit::links::LauncherLink;
use shell_ui_kit::links::LauncherOpening;
use shell_ui_kit::links::OpenSerial;
use shell_ui_kit::links::Reveal;
use shell_ui_kit::services::Services;
use ui_components::components::menus::palette::palette_claim::FieldKey;
use ui_components::components::menus::palette::palette_motion::PaletteHandle;
use ui_components::components::menus::palette::palette_motion::use_palette_handle;
use ui_components::focus::request::FocusRequest;
use ui_components::focus::request::use_focus_request;
use ui_components::prelude::*;

/// The stderr line for one opening: from the request's arrival (`bardo-shell launcher toggle|open`)
/// to the first frame the compositor showed of the panel. The daemon's
/// `launcher.open_latency_ms` times the IPC dispatch alone.
pub fn first_frame_line(elapsed: std::time::Duration) -> String {
    format!(
        "launcher.open_to_frame_ms={:.3}",
        elapsed.as_secs_f64() * 1000.0
    )
}

/// Everything the panel's handlers reach. Clone is cheap.
#[derive(Clone)]
pub(crate) struct PanelCtx {
    pub(crate) output: OutputId,
    pub(crate) link: LauncherLink,
    pub(crate) shown: ReadSignal<Reveal<LauncherOpening>>,
    pub session: Signal<Session>,
    /// The pane state: the preview pane, "Show More", Tab's ring.
    pub pane: Signal<PaneSession>,
    /// The palette field's focus: asked for again when the actions menu closes.
    pub field: FocusRequest,
    /// The selected row's rect, as the palette reports it: where the actions menu hangs.
    pub row: Signal<Option<Rect>>,
    pub(crate) results: ReadSignal<Results>,
    pub(crate) services: Services,
    pub(crate) providers: LauncherProviders,
    pub(crate) surface: Option<SurfaceHandle>,
    /// Where a System row asks for its action (the daemon gives every root one; a demo or a test
    /// may not).
    pub(crate) actions: Option<ActionLink>,
    pub(crate) picking: CopyValue<Picking>,
    /// How many times the preview pane has finished leaving (the UI kit's `on_hidden`).
    pub(crate) left: Signal<u64>,
    /// The UI kit's palette handle: a Show More / Show Less run here, not through the
    /// palette's own Enter or click, still plays the group's rise or heal.
    pub(crate) palette: PaletteHandle,
    /// The window's keymap: a key is resolved to its shared action here, never by modifier.
    pub(crate) keys: Keys,
}

/// The panel's state and handlers on `output`, following the shared launcher state.
pub(crate) fn use_panel(output: OutputId, results: ReadSignal<Results>) -> PanelCtx {
    let link = use_context::<LauncherLink>();
    let services = use_services();
    let providers = use_hook(consume_context::<LauncherProviders>);
    let surface = try_use_context::<SurfaceHandle>();
    let shown = use_shown(&link);
    use_follow_visibility(shown, output);
    // The panel is the parent of its `Ds` (`SurfaceRoot`): it makes the window's keymap, which
    // the `Ds` below then finds and shares.
    let keys = ui_components::keys::use_keys_provider();
    let ctx = PanelCtx {
        output,
        link,
        shown,
        session: use_signal(Session::default),
        pane: use_signal(PaneSession::default),
        field: use_focus_request(),
        row: use_signal(|| None),
        results,
        services,
        providers,
        surface,
        actions: use_link::<ActionLink>(),
        picking: use_hook(|| CopyValue::new(Picking::No)),
        left: use_signal(|| 0),
        palette: use_palette_handle(),
        keys,
    };
    use_hook(|| register_own_actions(keys));
    use_openings(ctx.clone());
    // The assistant's rows come from its own state, which the search does not watch: ask again
    // whenever the conversation moves, in assistant mode.
    let assistant = use_service::<shell_model::assistant::AssistantService>();
    use_effect({
        let ctx = ctx.clone();
        move || {
            let _ = assistant.read();
            ctx.assistant_refresh();
        }
    });
    ctx
}

/// Declare the launcher's own actions with the keymap, once per window. A conflict is told, not
/// fatal: the actions then have no key and the rows draw none.
fn register_own_actions(keys: Keys) {
    let Ok(app) = keymap::AppId::new(shell_launcher::APP) else {
        return;
    };
    if let Err(conflict) = keys.register(&app, &shell_launcher::registration(&app)) {
        eprintln!("bardo-shell: launcher keys: {conflict}");
    }
}

/// Start a session on every opening on this output; cancel the search on a close.
fn use_openings(ctx: PanelCtx) {
    let mut last = use_hook(|| CopyValue::new(None::<(OpenSerial, LauncherMode)>));
    use_effect(move || {
        let opening = ctx.opening_tracked();
        let seen = *last.peek();
        match (opening, seen) {
            (Some(opening), seen) if seen.map(|(serial, _)| serial) != Some(opening.serial) => {
                last.set(Some((opening.serial, opening.mode)));
                ctx.opened(&opening);
            }
            // The same opening in another mode: the double tap switched it in place.
            (Some(opening), Some((_, mode))) if mode != opening.mode => {
                last.set(Some((opening.serial, opening.mode)));
                ctx.mode_changed(&opening);
            }
            (None, Some(_)) => {
                last.set(None);
                ctx.link.show_rows(None);
                let _ = ctx.services.results.control.send(SearchCommand::Cancel);
            }
            _ => {}
        }
    });
}

impl PanelCtx {
    /// The opening on this output, if the launcher shows here.
    pub fn opening(&self) -> Option<LauncherOpening> {
        self.shown
            .peek()
            .opening()
            .filter(|o| o.output == self.output)
            .cloned()
    }

    /// [`PanelCtx::opening`], subscribing the caller to changes.
    pub fn opening_tracked(&self) -> Option<LauncherOpening> {
        self.shown
            .read()
            .opening()
            .filter(|o| o.output == self.output)
            .cloned()
    }

    /// A new opening: a fresh session over the results so far, its first query, and the
    /// latency from the request to the first frame the compositor showed.
    fn opened(&self, opening: &LauncherOpening) {
        let since = self.results.peek().generation;
        let mut session = self.session;
        session.set(Session::opened(opening, since));
        let mut pane = self.pane;
        pane.set(PaneSession {
            serial: opening.serial,
            ..PaneSession::default()
        });
        let mut row = self.row;
        row.set(None);
        // Whatever a pick of the last opening was still waiting for is not this opening's.
        let mut picking = self.picking;
        picking.set(Picking::No);
        let filter = crate::launcher::session::filter_for(opening.mode, opening.scope);
        self.search(&opening.query, filter);
        if opening.mode == LauncherMode::Assistant {
            self.assistant_send(shell_model::assistant::AssistantCommand::Open);
        }
        if let Some(surface) = self.surface.clone() {
            let requested = opening.requested;
            spawn(async move {
                let drive = surface.drive_frames();
                let _tick = surface.next_frame().await;
                drop(drive);
                eprintln!(
                    "{}",
                    first_frame_line(base_machine::time::clock::since(requested))
                );
            });
        }
    }

    /// The session as it stands for the current opening.
    pub(crate) fn current(&self) -> Option<Session> {
        self.opening()
            .map(|opening| self.session.peek().for_opening(&opening))
    }

    /// The pane state as it stands for the current opening.
    pub(crate) fn current_pane(&self) -> Option<PaneSession> {
        self.opening()
            .map(|opening| self.pane.peek().for_serial(opening.serial))
    }

    /// What `session` shows over the latest results, with `pane`'s sections opened.
    pub(crate) fn view_of(&self, session: &Session, expanded: &Expanded) -> View {
        view(
            &self.results.peek(),
            session.since,
            &session.query,
            session.keys.filter,
            expanded,
        )
    }

    /// A key reached the surface's root: the keys the machine reads from the field must not
    /// take Blitz's default (Tab moves the focus off the field), as they bubble past.
    pub fn root_key(&self, event: &KeyboardEvent) {
        if matches!(
            self.launcher_key_of(event),
            Some(LauncherKey::Tab | LauncherKey::ShiftTab | LauncherKey::Actions)
        ) {
            event.prevent_default();
        }
    }

    /// The panel's key `event` is, when it handles it.
    pub(crate) fn launcher_key_of(&self, event: &KeyboardEvent) -> Option<LauncherKey> {
        let (key, modifiers) = (event.key(), event.modifiers());
        launcher_key(&key, modifiers, self.resolved(&key, modifiers).as_ref())
    }

    /// The shared action the keymap makes of `key` with `modifiers` held in the palette's field.
    pub(crate) fn resolved(&self, key: &Key, modifiers: Modifiers) -> Option<keymap::Action> {
        self.keys
            .resolve(key, modifiers, keymap::Context::TextEntry)
    }

    /// The palette asked for row `index` (Up, Down, the pointer): it becomes the selection.
    pub fn select(&self, index: usize) {
        let Some(session) = self.current() else {
            return;
        };
        if session.keys.actions != ActionsMenu::Closed || session.keys.selected == index {
            return;
        }
        let mut store = self.session;
        store.set(Session {
            keys: LauncherState {
                selected: index,
                ..session.keys
            },
            ..session
        });
    }

    /// `key` through the keyboard machine: Tab visits the providers of Tab's ring and asks the
    /// new filter's provider alone (`SearchCommand::Filtered`), an Escape the machine does not
    /// keep for the actions menu closes the launcher, an Enter runs the selected line.
    pub fn press(&self, key: LauncherKey) {
        let (Some(session), Some(pane)) = (self.current(), self.current_pane()) else {
            return;
        };
        let shown = self.view_of(&session, &pane.expanded);
        let selected = shown.row(session.keys.selected);
        let actions = selected.as_ref().map_or(0, |item| item.actions.len());
        let was = session.keys.filter;
        let (keys, outs) = step(session.keys, key, shown.len(), actions);
        let keys = match key {
            LauncherKey::Tab | LauncherKey::ShiftTab if keys.actions == ActionsMenu::Closed => {
                let ring = match was {
                    Filter::All => ring_for(&session.query, shown.providers()),
                    Filter::Only(_) => pane.ring.clone(),
                };
                let next = match key {
                    LauncherKey::ShiftTab => previous_filter,
                    _ => next_filter,
                };
                // There is no "every provider" in a prompt: Tab leaves the filter alone.
                let filter = if self.in_assistant_mode() {
                    was
                } else {
                    next_in_ring(was, &ring, next)
                };
                self.store_pane(PaneSession {
                    ring,
                    preview: PreviewState::default(),
                    ..pane
                });
                self.search(&session.query, filter);
                LauncherState {
                    filter,
                    selected: 0,
                    ..keys
                }
            }
            _ => keys,
        };
        let closing =
            session.keys.actions != ActionsMenu::Closed && keys.actions == ActionsMenu::Closed;
        let mut store = self.session;
        store.set(Session { keys, ..session });
        if closing {
            self.field.request();
        }
        for out in outs {
            match out {
                LauncherOut::Close => self.link.close(),
                LauncherOut::Activate { row, choice } => self.run_line(&shown, row, choice),
                LauncherOut::Action { row, action } => {
                    let id = shown
                        .row(row)
                        .and_then(|item| item.actions.get(action).map(|a| a.id.clone()));
                    if let Some(id) = id {
                        self.run_line(&shown, row, Choice::Action(id));
                    }
                }
            }
        }
    }

    /// Run line `index` of `shown` (a debug Enter; the palette's own Enter comes as a pick).
    pub(crate) fn run_line(&self, shown: &View, index: usize, choice: Choice) {
        match shown.row(index) {
            Some(item) => self.pick(&RowRef::of(&item), choice),
            None => {
                if let Some(section) = shown.lines().get(index).and_then(|line| match line {
                    crate::launcher::view::Line::More { section, .. } => Some(*section),
                    crate::launcher::view::Line::Row(_) => None,
                }) {
                    self.toggle_section(section);
                }
            }
        }
    }

    /// Ask for `text` under `filter`: every provider, or the filtered one alone.
    pub(crate) fn search(&self, text: &str, filter: Filter) {
        let command = match filter {
            Filter::All => SearchCommand::Query(text.to_owned()),
            Filter::Only(provider) => SearchCommand::Filtered {
                text: text.to_owned(),
                provider,
            },
        };
        let _ = self.services.results.control.send(command);
    }

    /// The field's text changed: a new generation of results.
    pub fn typed(&self, text: String) {
        let Some(current) = self.current() else {
            let _ = self
                .services
                .results
                .control
                .send(SearchCommand::Query(text));
            return;
        };
        if let Some(pane) = self.current_pane() {
            let (preview, _) = self.step_pane(&pane, &current, PreviewKey::Typed);
            self.store_pane(PaneSession {
                preview,
                expanded: Expanded::default(),
                ..pane
            });
        }
        let filter = current.keys.filter;
        let mut session = self.session;
        session.set(current.typed(text.clone()));
        self.search(&text, filter);
    }

    /// Keep `pane` as this opening's pane state.
    pub(crate) fn store_pane(&self, pane: PaneSession) {
        let mut store = self.pane;
        store.set(pane);
    }

    /// The preview pane has played out its leaving: the palette drops its `aside`.
    pub(crate) fn pane_gone(&self) {
        let mut left = self.left;
        left += 1;
    }

    /// Open or close `section`'s hidden rows; the selection stays on its line.
    /// Its line moves (below the added rows, or up past the removed ones), so the selection
    /// follows it: left on the old index it would land on another row.
    pub(crate) fn toggle_section(&self, section: shell_launcher::Section) {
        let (Some(session), Some(pane)) = (self.current(), self.current_pane()) else {
            return;
        };
        let expanded = toggled(&pane.expanded, section);
        self.palette.mark_group_action(section.title());
        let line = self.view_of(&session, &expanded).more_line(section);
        self.store_pane(PaneSession { expanded, ..pane });
        match line {
            Some(selected) if selected != session.keys.selected => {
                let mut store = self.session;
                store.set(Session {
                    keys: LauncherState {
                        selected,
                        ..session.keys
                    },
                    ..session
                });
            }
            Some(_) | None => {}
        }
    }

    /// A row (or one of its actions) was chosen: count it, carry out what its provider says,
    /// then close. With the preview pane's control `n` holding the keyboard, Enter runs that
    /// control's action.
    pub fn pick(&self, row: &RowRef, choice: Choice) {
        let Some(session) = self.current() else {
            return;
        };
        if behind_menu(&session.keys, &choice) {
            return;
        }
        let mut picking = self.picking;
        let results = self.results.peek().clone();
        let Some(item) = row.find(fresh(&results, session.since)).cloned() else {
            return;
        };
        let choice = self.pane_choice(&item, choice);
        // Chosen first: the runner looks the row up among the current rows, which closing
        // clears.
        let _ = self.services.results.control.send(SearchCommand::Chosen {
            key: ItemKey::of(item.provider, &item.id),
            choice: choice.clone(),
        });
        let effect = effect_of(self.providers.activation(&item, &choice));
        let effect = match self.current_pane() {
            Some(pane) => {
                let shown = self.view_of(&session, &pane.expanded);
                with_results(effect, results.generation, file_results(&shown.rows()))
            }
            None => effect,
        };
        picking.set(Picking::starting(std::time::Instant::now()));
        if let LauncherEffect::Insert(text) = &effect {
            // The field takes the text and the launcher stays; the palette's `onclose` that
            // came with an Enter is ignored for this turn.
            self.typed(text.clone());
            spawn(async move { picking.set(Picking::No) });
            return;
        }
        let from = EffectFrom {
            surface: self.surface.clone(),
            output: self.output,
            actions: self.actions.clone(),
        };
        let (services, link) = (self.services.clone(), self.link.clone());
        let again = match &effect {
            // A forgotten entry leaves the rows: ask again so it goes (the launcher stays).
            LauncherEffect::ForgetClipboard(_) => {
                Some((session.query.clone(), session.keys.filter))
            }
            _ => None,
        };
        let ctx = self.clone();
        let sent = matches!(
            effect,
            LauncherEffect::Assistant(shell_launcher::AssistantAct::Send { .. })
        );
        spawn(async move {
            let after = effect.after();
            if let Err(error) = run_effect(effect, &from, &services).await {
                eprintln!("bardo-shell: launcher: {error}");
            }
            if sent {
                // The prompt is sent: the field empties.
                ctx.typed(String::new());
            }
            if after == AfterEffect::Close {
                link.close();
            }
            if let Some((query, filter)) = again {
                ctx.search(&query, filter);
            }
            picking.set(Picking::No);
        });
    }

    /// The palette asked to close (Escape, Enter, a press outside its card). Deferred a turn,
    /// so a pick that follows in the same handler keeps the panel mapped for its token. An
    /// Escape the preview pane takes never reaches the palette (`claim`).
    pub fn dismissed(&self) {
        let (picking, link) = (self.picking, self.link.clone());
        spawn(async move {
            if !picking.peek().holds_close(std::time::Instant::now()) {
                link.close();
            }
        });
    }

    /// The actions menu closed (Escape, a pick, a press outside it): it unmounts and the field
    /// has the keyboard back, the palette and its selection as they were.
    pub fn actions_closed(&self) {
        if let Some(session) = self.current() {
            let mut store = self.session;
            store.set(Session {
                keys: LauncherState {
                    actions: ActionsMenu::Closed,
                    ..session.keys
                },
                ..session
            });
        }
        self.field.request();
    }
}

impl PanelCtx {
    /// Whether the opening on this output is in assistant mode.
    pub(crate) fn in_assistant_mode(&self) -> bool {
        self.opening()
            .is_some_and(|opening| opening.mode == LauncherMode::Assistant)
    }

    /// Tell the assistant service something.
    pub(crate) fn assistant_send(&self, command: AssistantCommand) {
        if let Err(error) = self.services.assistant.control.send(command) {
            eprintln!("bardo-shell: launcher: {error}");
        }
    }

    /// The panel's mode changed in place (the same opening): becoming a prompt keeps the search
    /// text aside and empties the field; going back puts it back. The rows follow the mode.
    pub(crate) fn mode_changed(&self, opening: &LauncherOpening) {
        let Some(session) = self.current() else {
            return;
        };
        let keys = |keys: LauncherState| LauncherState {
            filter: filter_for(opening.mode, opening.scope),
            selected: 0,
            ..keys
        };
        let next = match opening.mode {
            LauncherMode::Assistant => Session {
                kept: Some(session.query.clone()),
                query: String::new(),
                keys: keys(session.keys),
                ..session
            },
            LauncherMode::Search => Session {
                query: session.kept.clone().unwrap_or_default(),
                kept: None,
                keys: keys(session.keys),
                ..session
            },
        };
        let (query, filter) = (next.query.clone(), next.keys.filter);
        let mut store = self.session;
        store.set(next);
        self.search(&query, filter);
        self.field.request();
        if opening.mode == LauncherMode::Assistant {
            self.assistant_send(AssistantCommand::Open);
        }
    }

    /// A key before the palette reads it, in assistant mode: Escape puts the assistant away,
    /// Command-period stops the agent. `false` when it is not one of those or the mode is not the
    /// assistant's.
    pub(crate) fn assistant_claim(
        &self,
        key: &Key,
        modifiers: Modifiers,
        action: Option<&keymap::Action>,
    ) -> bool {
        if !self.in_assistant_mode() {
            return false;
        }
        match assistant_key(key, modifiers, action) {
            Some(AssistantKey::Escape) => {
                // The summon decides whether Escape closes the panel or restores the search it
                // came from; a panel nobody summoned has no summon to ask.
                let summoned = matches!(
                    self.services.assistant.state.borrow().summon,
                    Summon::InLauncher { .. }
                );
                if summoned {
                    self.assistant_send(AssistantCommand::Dismiss);
                } else {
                    self.link.close();
                }
                true
            }
            Some(AssistantKey::Stop) => {
                self.assistant_send(AssistantCommand::Stop);
                true
            }
            None => false,
        }
    }

    /// The conversation moved (an update arrived, a question was asked): ask again for the rows it
    /// makes, in assistant mode.
    pub(crate) fn assistant_refresh(&self) {
        if !self.in_assistant_mode() {
            return;
        }
        if let Some(session) = self.current() {
            self.search(&session.query, session.keys.filter);
        }
    }
}

impl PanelCtx {
    /// The UI kit's key claim: a key the field got, before the palette, the field or `onkey`.
    pub fn claim(&self, key: &FieldKey) -> bool {
        let (pressed, modifiers) = (key.event.key(), key.event.modifiers());
        let action = self.resolved(&pressed, modifiers);
        if self.launcher_key_of(&key.event) == Some(LauncherKey::Actions) {
            return false;
        }
        if self.assistant_claim(&pressed, modifiers, action.as_ref()) {
            return true;
        }
        if let Some(action) = action {
            return self.run_action(&action);
        }
        let Some(pane) = self.current_pane() else {
            return false;
        };
        let place = KeyPlace {
            pane: pane.preview.pane,
            focus: pane.preview.focus,
            layout: self.selected_layout(),
        };
        let Some(preview) = pane_key(&pressed, modifiers, caret_of(key.caret), place) else {
            return false;
        };
        let outs = self.preview_key(preview);
        !(outs.contains(&PreviewOut::PassToField) || outs.contains(&PreviewOut::CloseLauncher))
    }

    /// A key the palette's field got and nobody claimed, after the palette read it (it has moved
    /// the selection on Up and Down): Tab's filter, ⌘K, and the moves that make Space Quick
    /// Look.
    pub fn field_key(&self, event: &KeyboardEvent) {
        match self.launcher_key_of(event) {
            Some(key @ (LauncherKey::Tab | LauncherKey::ShiftTab | LauncherKey::Actions)) => {
                event.prevent_default();
                self.press(key);
            }
            Some(LauncherKey::Up | LauncherKey::Down) => {
                self.preview_key(PreviewKey::Moved);
            }
            // ← and → the claim passed on an emoji cell: the palette moved the cell.
            None if matches!(
                event.key(),
                Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight)
            ) && self.selected_layout() == Layout::Grid =>
            {
                self.preview_key(PreviewKey::Moved);
            }
            _ => {}
        }
    }

    /// A press on the pane's control `index`: the selected row's action there.
    pub(crate) fn run_pane_action(&self, index: usize) {
        let Some(item) = self.selected_row() else {
            return;
        };
        if let Some(action) = item.actions.get(index) {
            self.pick(&RowRef::of(&item), Choice::Action(action.id.clone()));
        }
    }

    /// The choice a pick of `item` makes: with the pane's control `n` holding the keyboard,
    /// that control's action; else `choice`.
    pub(crate) fn pane_choice(&self, item: &Item, choice: Choice) -> Choice {
        let focus = self.current_pane().and_then(|pane| pane.preview.focus);
        match (focus, choice) {
            (Some(n), Choice::Primary) => item
                .actions
                .get(n)
                .map_or(Choice::Primary, |action| Choice::Action(action.id.clone())),
            (_, choice) => choice,
        }
    }

    /// `key` through the pane's machine; returns what came out.
    pub(crate) fn preview_key(&self, key: PreviewKey) -> Vec<PreviewOut> {
        let (Some(session), Some(pane)) = (self.current(), self.current_pane()) else {
            return Vec::new();
        };
        let (preview, outs) = self.step_pane(&pane, &session, key);
        self.store_pane(PaneSession { preview, ..pane });
        if outs.contains(&PreviewOut::FocusField) {
            self.field.request();
        }
        outs
    }

    /// The machine's step for `key` over the selected row.
    pub(crate) fn step_pane(
        &self,
        pane: &PaneSession,
        session: &Session,
        key: PreviewKey,
    ) -> (PreviewState, Vec<PreviewOut>) {
        let selected = self
            .view_of(session, &pane.expanded)
            .row(session.keys.selected);
        let previewable = !matches!(
            selected.as_ref().map(preview_for),
            Some(Preview::None) | None
        );
        let controls = selected.map_or(0, |item| item.actions.len());
        step_preview(pane.preview, key, previewable, controls)
    }

    /// How the selected line is laid out: a cell of the emoji grid, or a list line.
    fn selected_layout(&self) -> Layout {
        match (self.current(), self.current_pane()) {
            (Some(session), Some(pane)) => self
                .view_of(&session, &pane.expanded)
                .layout(session.keys.selected),
            _ => Layout::List,
        }
    }

    /// The selected row, if the selection is on a row.
    fn selected_row(&self) -> Option<Item> {
        let (session, pane) = (self.current()?, self.current_pane()?);
        self.view_of(&session, &pane.expanded)
            .row(session.keys.selected)
    }

    /// An action the keymap made of a key: Quick Look and `shell.focus-pane` are the pane's; any
    /// other runs the selected row's action bound to it (H5), and nothing else hears it.
    fn run_action(&self, action: &keymap::Action) -> bool {
        if *action == keymap::Action::Standard(keymap::StandardAction::QuickLook) {
            self.preview_key(PreviewKey::QuickLook);
            return true;
        }
        if OwnAction::of(action) == Some(OwnAction::FocusPane) {
            self.preview_key(PreviewKey::CommandRight);
            return true;
        }
        let Some(item) = self.selected_row() else {
            return false;
        };
        match action_for_key(&item, action) {
            Some(id) => {
                self.pick(&RowRef::of(&item), Choice::Action(id.clone()));
                true
            }
            None => false,
        }
    }
}

/// The UI kit's caret as the pane's machine reads it: a caret nobody could read is not at the end
/// (→ moves it; ⌘Y and ⌘→ still reach the pane).
fn caret_of(caret: ui_components::host::caret::Caret) -> Caret {
    match caret {
        ui_components::host::caret::Caret::AtEnd => Caret::AtEnd,
        ui_components::host::caret::Caret::Inside | ui_components::host::caret::Caret::Unknown => {
            Caret::Inside
        }
    }
}

#[cfg(test)]
mod tests {
    use super::caret_of;
    use crate::launcher::preview::keys::Caret;

    #[test]
    fn only_a_caret_read_at_the_end_is_at_the_end() {
        assert_eq!(
            caret_of(ui_components::host::caret::Caret::AtEnd),
            Caret::AtEnd
        );
        assert_eq!(
            caret_of(ui_components::host::caret::Caret::Inside),
            Caret::Inside
        );
        assert_eq!(
            caret_of(ui_components::host::caret::Caret::Unknown),
            Caret::Inside
        );
    }
}
