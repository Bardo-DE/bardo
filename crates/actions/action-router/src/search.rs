//! The registry, the shadow index and what is found through it: an app pushes titles (or ships
//! them in a search file, or has them brought back from an earlier login) so the launcher can
//! search without waking it, and a search is answered from the index alone: it never asks an app.
//! Entries that come from outside a request keep only the kinds the manifest marks as indexed,
//! as a push does. The owner is the connection, never a field; the
//! router labels each title from its kind's declared trust, so an app cannot call somebody
//! else's words its own.

use crate::router::Router;
use crate::seams::{AppLink, Seams};
use account_core::AppName;
use action_context::index::IndexAction;
use action_context::index::IndexEvent;
use action_context::labels::app_label;
use action_context::state::RouterState;
use action_core::{
    CallRefusal, Hit, IndexBatch, IndexEntry, IndexState, LinkError, SearchAsk, SearchScope,
    SuggestAsk,
};
use action_manifest::TitleTrust;
use action_vocab::EntityRef;
use action_wire::{CallerId, IntentsReply, WireRefusal};
use provenance::{
    EntityId, EntityKey, EntityKind, Label, Labelled, SpaceId, SpaceScope, UnixSeconds,
};
use std::collections::{BTreeMap, BTreeSet};

/// How an entry matches the words, best first (the order of the variants is the order of the
/// hits).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// The title starts with the words.
    TitleStarts,
    /// The title contains them.
    TitleContains,
    /// A keyword contains them.
    Keyword,
    /// The subtitle contains them.
    Subtitle,
}

/// How `entry` matches `text` (case does not matter), or `None` when it does not.
fn rank_of(entry: &IndexEntry, text: &str) -> Option<Rank> {
    let needle = text.to_lowercase();
    let title = entry.title.to_lowercase();
    if title.starts_with(&needle) {
        Some(Rank::TitleStarts)
    } else if title.contains(&needle) {
        Some(Rank::TitleContains)
    } else if entry
        .keywords
        .iter()
        .any(|k| k.to_lowercase().contains(&needle))
    {
        Some(Rank::Keyword)
    } else if entry.subtitle.to_lowercase().contains(&needle) {
        Some(Rank::Subtitle)
    } else {
        None
    }
}

fn refuse(why: WireRefusal) -> IntentsReply {
    IntentsReply::Refused(why)
}

/// How a call to an app that could not answer reads to its caller.
fn link_refusal(fault: LinkError, app: &AppName) -> CallRefusal {
    match fault {
        LinkError::Timeout => CallRefusal::Timeout,
        LinkError::Unavailable | LinkError::Malformed => CallRefusal::AppUnavailable(app.clone()),
    }
}

/// The entries of `app` of a kind its manifest indexes, by kind and key; none when the app has
/// no manifest.
fn indexed_only(
    st: &RouterState,
    app: &AppName,
    entries: Vec<IndexEntry>,
) -> BTreeMap<(EntityKind, EntityKey), IndexEntry> {
    let Some(manifest) = st.registry.get(app) else {
        return BTreeMap::new();
    };
    let indexed = |kind: &EntityKind| {
        manifest
            .manifest()
            .entities
            .iter()
            .any(|e| e.index && &e.kind == kind)
    };
    entries
        .into_iter()
        .filter(|e| indexed(&e.kind))
        .map(|e| ((e.kind.clone(), e.key.clone()), e))
        .collect()
}

/// The label of a title the app pushed, from the trust its kind declares.
fn title_label(st: &RouterState, app: &AppName, entry: &IndexEntry) -> Label {
    let trust = st
        .registry
        .get(app)
        .and_then(|m| m.manifest().entities.iter().find(|e| e.kind == entry.kind))
        .map(|e| (e.titles.clone(), e.class));
    match trust {
        Some((TitleTrust::AppAuthored, _)) | None => app_label(app),
        Some((TitleTrust::ThirdParty(source), class)) => Label::untrusted(
            source,
            class,
            match &entry.space {
                SpaceScope::Only(space) => space.clone(),
                SpaceScope::Any => SpaceId::desktop(),
            },
        ),
    }
}

/// The hit for an entry of `app`, its title labelled from the kind's declared trust.
fn hit_of(st: &RouterState, app: &AppName, entry: &IndexEntry) -> Hit {
    let label = title_label(st, app, entry);
    Hit {
        entity: EntityRef {
            id: EntityId {
                app: app.clone(),
                kind: entry.kind.clone(),
                key: entry.key.clone(),
            },
            title: Labelled {
                value: entry.title.clone(),
                label: label.clone(),
            },
            subtitle: Labelled {
                value: entry.subtitle.clone(),
                label,
            },
        },
        why: None,
    }
}

impl<S: Seams> Router<S> {
    /// `.Registry.Manifests`.
    pub(crate) fn manifests(&self) -> IntentsReply {
        IntentsReply::Manifests(self.locked().registry.all().cloned().collect())
    }

    /// `.Index.Reset`: the app starts an epoch and what it pushed before is forgotten.
    pub(crate) fn index_reset(&self, caller: &CallerId, epoch: u64) -> IntentsReply {
        let mut st = self.locked();
        let app = caller.app.name.clone();
        if st.registry.get(&app).is_none() {
            return refuse(WireRefusal::NotAllowed);
        }
        st.index_event(&app, IndexEvent::Reset(epoch));
        st.shadow.remove(&app);
        IntentsReply::Done
    }

    /// `.Index.Push`: a batch in the current epoch, for kinds the app declares as indexed.
    pub(crate) fn index_push(&self, caller: &CallerId, batch: IndexBatch) -> IntentsReply {
        let mut st = self.locked();
        let app = caller.app.name.clone();
        let indexed: BTreeSet<EntityKind> = match st.registry.get(&app) {
            Some(m) => m
                .manifest()
                .entities
                .iter()
                .filter(|e| e.index)
                .map(|e| e.kind.clone())
                .collect(),
            None => return refuse(WireRefusal::NotAllowed),
        };
        match st.index_event(&app, IndexEvent::Push(batch.epoch)) {
            IndexAction::RefuseAskReset => refuse(WireRefusal::Malformed),
            IndexAction::Accept | IndexAction::None => {
                let store = st.shadow.entry(app).or_default();
                for key in &batch.removals {
                    store.retain(|(_, k), _| k != key);
                }
                for entry in batch
                    .upserts
                    .into_iter()
                    .filter(|e| indexed.contains(&e.kind))
                {
                    store.insert((entry.kind.clone(), entry.key.clone()), entry);
                }
                IntentsReply::Done
            }
        }
    }

    /// `.Search.Query`: the hits of the index, best match first.
    pub(crate) fn search_query(&self, ask: &SearchAsk) -> IntentsReply {
        IntentsReply::Hits(self.search_indexed(ask))
    }

    /// The hits of the index: pushed and shipped entries, best match first and newest first
    /// among equals. No app is asked.
    pub fn search_indexed(&self, ask: &SearchAsk) -> Vec<Hit> {
        let st = self.locked();
        let wanted = |kind: &EntityKind| match &ask.scope {
            SearchScope::Everything => true,
            SearchScope::Kind(k) => k == kind,
        };
        let apps: BTreeSet<&AppName> = st.shadow.keys().chain(st.shipped.keys()).collect();
        let mut found: Vec<(Rank, UnixSeconds, Hit)> = apps
            .into_iter()
            .flat_map(|app| {
                let pushed = st.shadow.get(app);
                // A shipped entry gives way to a pushed one of the same kind and key.
                let own = st.shipped.get(app).into_iter().flat_map(|all| all.iter());
                let own = own.filter(|(id, _)| !pushed.is_some_and(|p| p.contains_key(*id)));
                pushed
                    .into_iter()
                    .flat_map(|p| p.values())
                    .chain(own.map(|(_, e)| e))
                    .filter(|e| wanted(&e.kind))
                    .filter_map(|e| Some((rank_of(e, &ask.text)?, e)))
                    .map(|(rank, e)| (rank, e.updated, hit_of(&st, app, e)))
                    .collect::<Vec<_>>()
            })
            .collect();
        found.sort_by_key(|(rank, updated, _)| (*rank, std::cmp::Reverse(*updated)));
        found.into_iter().map(|(_, _, hit)| hit).collect()
    }

    /// `.Run.Preview`.
    pub(crate) async fn run_preview(&self, id: &EntityId) -> IntentsReply {
        if !self.seams.link().running(&id.app).await {
            return refuse(WireRefusal::Call(link_refusal(
                LinkError::Unavailable,
                &id.app,
            )));
        }
        match self.seams.link().preview(&id.app, id).await {
            Ok(preview) => IntentsReply::Preview(preview),
            Err(fault) => refuse(WireRefusal::Call(link_refusal(fault, &id.app))),
        }
    }

    /// `.Run.Suggest`.
    pub(crate) async fn run_suggest(&self, ask: SuggestAsk) -> IntentsReply {
        let app = ask.action.app.clone();
        match self.seams.link().suggest(&app, ask).await {
            Ok(things) => IntentsReply::Suggestions(things),
            Err(fault) => refuse(WireRefusal::Call(link_refusal(fault, &app))),
        }
    }

    /// `.Context.Current`: what the person is doing in `app`. Only an app that is running is
    /// asked.
    pub(crate) async fn run_context(&self, app: AppName) -> IntentsReply {
        if !self.seams.link().running(&app).await {
            return refuse(WireRefusal::Call(link_refusal(
                LinkError::Unavailable,
                &app,
            )));
        }
        match self.seams.link().context(&app).await {
            Ok(snapshot) => IntentsReply::Context(Box::new(snapshot)),
            Err(fault) => refuse(WireRefusal::Call(link_refusal(fault, &app))),
        }
    }
}

impl<S: Seams> Router<S> {
    /// Installs the entries `app` ships, replacing what it shipped before. A `Reset` never
    /// removes them.
    pub fn ship_index(&self, app: &AppName, entries: Vec<IndexEntry>) {
        let mut st = self.locked();
        let kept = indexed_only(&st, app, entries);
        st.shipped.insert(app.clone(), kept);
    }

    /// Brings back what `app` pushed in an earlier login. Its index state stays unknown, so its
    /// next `Reset` or `Push` proceeds as for any app that has just started.
    pub fn restore_index(&self, app: &AppName, entries: Vec<IndexEntry>) {
        let mut st = self.locked();
        let kept = indexed_only(&st, app, entries);
        st.shadow.insert(app.clone(), kept);
        st.index.insert(app.clone(), IndexState::Unknown);
    }

    /// Whether a manifest of `app` is installed.
    pub fn has_manifest(&self, app: &AppName) -> bool {
        self.locked().registry.get(app).is_some()
    }

    /// The entries `app` has pushed now.
    pub fn pushed_entries(&self, app: &AppName) -> Vec<IndexEntry> {
        self.locked()
            .shadow
            .get(app)
            .map_or_default(|all| all.values().cloned().collect())
    }
}
