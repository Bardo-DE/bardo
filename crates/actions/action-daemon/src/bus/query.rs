//! The read-mostly interfaces: the registry, the index, search and context.

use super::{Gateway, json, parsed};
use action_dbus::IntentsError;
use action_vocab::Generation;
use action_wire::{IntentsReply, IntentsRequest};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;

pub(crate) struct RegistryBus(pub(crate) Gateway);

#[zbus::interface(name = "org.bardo.Intents1.Registry")]
impl RegistryBus {
    async fn manifests(
        &self,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<Vec<(String, String)>, IntentsError> {
        let all = self
            .0
            .ask(&header, IntentsRequest::Manifests, |r| match r {
                IntentsReply::Manifests(all) => Some(all),
                _ => None,
            })
            .await?;
        all.iter()
            .map(|m| {
                let text = super::render(m)?;
                Ok((m.manifest().app.to_string(), text))
            })
            .collect()
    }

    #[zbus(signal)]
    async fn manifest_changed(emitter: &SignalEmitter<'_>, app: &str) -> zbus::Result<()>;
}

pub(crate) struct IndexBus(pub(crate) Gateway);

#[zbus::interface(name = "org.bardo.Intents1.Index")]
impl IndexBus {
    async fn push(
        &self,
        batch: String,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), IntentsError> {
        self.0
            .done(&header, IntentsRequest::IndexPush(json(&batch)?))
            .await
    }

    async fn reset(
        &self,
        epoch: u64,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), IntentsError> {
        self.0
            .done(&header, IntentsRequest::IndexReset { epoch })
            .await
    }
}

pub(crate) struct SearchBus(pub(crate) Gateway);

#[zbus::interface(name = "org.bardo.Intents1.Search")]
impl SearchBus {
    async fn query(
        &self,
        text: String,
        scope: String,
        generation: u64,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<String, IntentsError> {
        let ask = action_core::SearchAsk {
            text,
            scope: json(&scope)?,
            generation: Generation(generation),
        };
        let caller = self.0.caller(&header).await?;
        let hits = (self.0.search)(caller, &ask)
            .ok_or_else(|| IntentsError::NotAllowed("not for this caller".into()))?;
        super::render(&hits)
    }

    async fn cancel(
        &self,
        generation: u64,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), IntentsError> {
        self.0
            .done(
                &header,
                IntentsRequest::SearchCancel(Generation(generation)),
            )
            .await
    }

    #[zbus(signal)]
    async fn hits(emitter: &SignalEmitter<'_>, generation: u64, hits: &str) -> zbus::Result<()>;
}

pub(crate) struct ContextBus(pub(crate) Gateway);

#[zbus::interface(name = "org.bardo.Intents1.Context")]
impl ContextBus {
    async fn current(
        &self,
        app: String,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<String, IntentsError> {
        let request = IntentsRequest::Context {
            app: parsed(&app, account_core::AppName::parse)?,
        };
        self.0
            .answer(&header, request, |reply| {
                super::or_refused(reply, |r| match r {
                    IntentsReply::Context(view) => Some(*view),
                    _ => None,
                })
            })
            .await
    }
}
