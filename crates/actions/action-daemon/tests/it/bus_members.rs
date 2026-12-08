//! Every member of `org.bardo.Intents1` over a real bus: actiond's `serve_on` on one end, the
//! client's `DbusTransport` on the other, and a second router, in process, given the same
//! requests as the same caller. Whatever the transport, the reply must be the router's own, so
//! the codec of each member (the JSON of its arguments, the Request objects of the members that
//! wait, the bus errors of a request refused before it was a call) is held to the router
//! instead of to a second opinion of what it should say.
//!
//! Also: the introspection of what actiond serves is `dbus/org.bardo.Intents1.xml`, and the
//! caller's identity is derived from the connection, never sent.

use crate::support::world::*;
use action_client::{Transport, TransportError};
use action_core::*;
use action_dbus::{Bus, introspection};
use action_vocab::{
    ActionRef, Args, CallRequest, CallerRole, Generation, Origin, ParamName, TargetValue, UndoId,
};
use action_wire::{CallerId, IntentsReply, IntentsRequest, JournalFilter, Member, WireRefusal};
use base_ids::Count;
use provenance::{ActionName, EntityId, EntityKey, EntityKind, SpaceId, SpaceScope, UnixSeconds};
use std::collections::BTreeSet;

fn space(name: &str) -> SpaceId {
    SpaceId::parse(name).expect("space")
}

fn mail() -> account_core::AppName {
    app("org.bardo.Mail")
}

fn thread(key: &str) -> EntityId {
    EntityId {
        app: mail(),
        kind: EntityKind::parse("mail.thread").expect("kind"),
        key: EntityKey::parse(key).expect("key"),
    }
}

fn act(name: &str) -> ActionRef {
    ActionRef {
        app: mail(),
        name: ActionName::parse(name).expect("action"),
    }
}

fn call(name: &str, key: &str) -> CallRequest {
    CallRequest {
        action: act(name),
        target: TargetValue::Entities(vec![thread(key)]),
        args: Args::new(),
        origin: Origin::Launcher,
    }
}

/// Two routers that must answer alike: the one on the bus and the one in the test.
struct Pair {
    transport: action_client::DbusTransport,
    local: action_router::Router<action_fake::FakeSeams>,
    caller: CallerId,
    covered: BTreeSet<Member>,
}

impl Pair {
    /// Sends `request` both ways and asserts the replies are one.
    async fn both(&mut self, request: IntentsRequest) -> IntentsReply {
        self.covered.insert(request.member());
        let over_bus = self
            .transport
            .call(request.clone())
            .await
            .unwrap_or_else(|e| panic!("{:?}: {e}", request.member()));
        let direct = self.local.handle(&self.caller, request.clone()).await;
        assert_eq!(
            over_bus,
            direct,
            "{:?} over the bus is not the router's own",
            request.member()
        );
        over_bus
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one test that sets a scenario up and checks it step by step"
)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_member_over_the_bus_answers_what_the_router_answers() {
    let world = Box::pin(World::serving(mail_router(), everything_config())).await;
    let (everything, _keep) = world.client(&[EVERYTHING]).await;
    // The connection is introduced as the sheet host, the highest standing one app holds: the role
    // that needs `compositor` in the table is not backed, and it has no more than that.
    let all_roles: Vec<CallerRole> = CallerRole::ALL
        .iter()
        .copied()
        .filter(|r| !matches!(r, CallerRole::App | CallerRole::Compositor))
        .collect();
    let mut pair = Pair {
        transport: everything,
        local: mail_router(),
        caller: caller(EVERYTHING, &all_roles),
        covered: BTreeSet::new(),
    };
    let (mail_transport, _mail_keep) = world.client(&["org.bardo.Mail"]).await;
    let local_mail = caller("org.bardo.Mail", &[]);

    // The registry: the installed manifests.
    let IntentsReply::Manifests(manifests) = pair.both(IntentsRequest::Manifests).await else {
        panic!("manifests");
    };
    assert!(!manifests.is_empty(), "the fixtures: {}", manifests.len());

    // The index is the owning app's, so another connection pushes it.
    let batch = IndexBatch {
        epoch: 1,
        upserts: vec![IndexEntry {
            key: EntityKey::parse("t1").expect("key"),
            kind: EntityKind::parse("mail.thread").expect("kind"),
            title: "Invoice".into(),
            subtitle: "from the world".into(),
            keywords: vec![],
            updated: UnixSeconds(1),
            space: SpaceScope::Only(space("work")),
        }],
        removals: vec![],
    };
    for request in [
        IntentsRequest::IndexReset { epoch: 1 },
        IntentsRequest::IndexPush(batch),
    ] {
        let over_bus = mail_transport.call(request.clone()).await.expect("index");
        let direct = pair.local.handle(&local_mail, request).await;
        assert_eq!(over_bus, direct);
        assert_eq!(over_bus, IntentsReply::Done);
        pair.covered
            .insert(IntentsRequest::IndexReset { epoch: 1 }.member());
        pair.covered.insert(
            IntentsRequest::IndexPush(IndexBatch {
                epoch: 1,
                upserts: vec![],
                removals: vec![],
            })
            .member(),
        );
    }
    // Search and its cancel.
    let ask = SearchAsk {
        text: "invoice".into(),
        scope: SearchScope::Everything,
        generation: Generation(1),
    };
    pair.both(IntentsRequest::Search(ask)).await;
    pair.both(IntentsRequest::SearchCancel(Generation(1))).await;

    pair.both(IntentsRequest::Context { app: mail() }).await;

    // Calls: a read, a dry run, a write, a refusal that is an answer, and the journal's undo.
    let read = pair
        .both(IntentsRequest::Perform {
            activation: None,
            call: call("mail.thread.read", "t2"),
            parent_window: None,
        })
        .await;
    assert!(
        matches!(read, IntentsReply::Performed(ref end) if end.is_ok()),
        "{read:?}"
    );
    let dry = pair
        .both(IntentsRequest::DryRun {
            call: call("mail.thread.archive", "t2"),
        })
        .await;
    assert!(matches!(dry, IntentsReply::Preview(_)), "{dry:?}");
    let archived = pair
        .both(IntentsRequest::Perform {
            activation: None,
            call: call("mail.thread.archive", "t2"),
            parent_window: None,
        })
        .await;
    assert!(
        matches!(archived, IntentsReply::Performed(_)),
        "{archived:?}"
    );
    let missing = pair
        .both(IntentsRequest::Perform {
            activation: None,
            call: call("mail.thread.nonesuch", "t2"),
            parent_window: None,
        })
        .await;
    assert!(
        matches!(missing, IntentsReply::Performed(ref end) if end.is_err()),
        "a refused call is an answer, not an error: {missing:?}"
    );
    let refused_dry = pair
        .both(IntentsRequest::DryRun {
            call: call("mail.thread.nonesuch", "t2"),
        })
        .await;
    assert!(
        matches!(refused_dry, IntentsReply::Refused(WireRefusal::Call(_))),
        "{refused_dry:?}"
    );
    pair.both(IntentsRequest::Preview(thread("t2"))).await;
    pair.both(IntentsRequest::Suggest(SuggestAsk {
        action: act("mail.message.send"),
        param: ParamName::parse("to").expect("param"),
        typed: "acc".into(),
    }))
    .await;
    let IntentsReply::Journal(rows) = pair
        .both(IntentsRequest::ControlJournal(JournalFilter {
            run: None,
            limit: Count(10),
        }))
        .await
    else {
        panic!("journal");
    };
    let entry = rows.first().map_or(UndoId(1), |row| row.id);
    pair.both(IntentsRequest::Undo(entry)).await;
    pair.both(IntentsRequest::UndoAll(UndoScope::Entry(entry)))
        .await;

    // The control centre: state, halt, resume, and the terminal's grants.
    pair.both(IntentsRequest::ControlState).await;
    pair.both(IntentsRequest::ControlHalt {
        scope: SpaceScope::Any,
        cause: HaltCause::ControlCentre,
    })
    .await;
    pair.both(IntentsRequest::ControlState).await;
    pair.both(IntentsRequest::ControlResume {
        scope: SpaceScope::Any,
    })
    .await;
    pair.both(IntentsRequest::ControlTerminalGrants).await;
    pair.both(IntentsRequest::ControlTerminalRevoke(act(
        "mail.thread.archive",
    )))
    .await;
    pair.both(IntentsRequest::ControlStandingGrants).await;
    pair.both(IntentsRequest::ControlStandingRevoke(
        permission_core::StandingGrantId::parse("sg-0000000000000000").expect("id"),
    ))
    .await;

    let missing: Vec<Member> = Member::ALL
        .iter()
        .copied()
        .filter(|m| !pair.covered.contains(m))
        .collect();
    assert!(
        missing.is_empty(),
        "members never called over the bus: {missing:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_caller_with_no_role_is_a_plain_app_and_an_unnamed_one_is_nobody() {
    let world = Box::pin(World::serving(mail_router(), everything_config())).await;
    // A plain app may read the registry, and nothing the launcher alone may do.
    let (plain, _keep) = world.client(&["org.bardo.Mail"]).await;
    let manifests = plain
        .call(IntentsRequest::Manifests)
        .await
        .expect("manifests");
    assert!(matches!(manifests, IntentsReply::Manifests(_)));
    let halt = plain
        .call(IntentsRequest::ControlHalt {
            scope: SpaceScope::Any,
            cause: HaltCause::ControlCentre,
        })
        .await
        .expect("a reply");
    assert_eq!(halt, IntentsReply::Refused(WireRefusal::NotAllowed));
    assert_eq!(
        world
            .router
            .handle(&caller("org.bardo.Mail", &[]), IntentsRequest::ControlState)
            .await,
        IntentsReply::Refused(WireRefusal::NotAllowed)
    );
    // A connection that owns no name and runs in an unnamed service unit has no identity: nobody.
    let (nobody, _keep) = world.client(&[]).await;
    let reply = nobody
        .call(IntentsRequest::Manifests)
        .await
        .expect("a reply");
    assert_eq!(reply, IntentsReply::Refused(WireRefusal::NotAllowed));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_name_the_configuration_does_not_list_gets_no_roles_even_if_it_says_it_is_shell() {
    // The role comes from the name the connection owns, never from anything in a body.
    let world = Box::pin(World::serving(mail_router(), everything_config())).await;
    let (impostor, _keep) = world.client(&["org.bardo.Shell"]).await;
    let reply = impostor
        .call(IntentsRequest::ControlHalt {
            scope: SpaceScope::Any,
            cause: HaltCause::ControlCentre,
        })
        .await
        .expect("a reply");
    assert_eq!(reply, IntentsReply::Refused(WireRefusal::NotAllowed));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_interfaces_actiond_serves_are_the_declared_ones() {
    let world = Box::pin(World::serving(mail_router(), everything_config())).await;
    let (client, connection) = world.client(&[EVERYTHING]).await;
    let _ = client;
    let proxy = zbus::fdo::IntrospectableProxy::builder(&connection)
        .destination(action_dbus::INTENTS_BUS)
        .expect("destination")
        .path(action_dbus::INTENTS_PATH)
        .expect("path")
        .build()
        .await
        .expect("proxy");
    let served = proxy.introspect().await.expect("introspection");
    // The bus adds the standard interfaces; what is ours is every `org.bardo.Intents1.*`
    // interface but `Request`, which lives at the request objects.
    let declared = introspection(Bus::Intents);
    for interface in ["Registry", "Index", "Search", "Run", "Context", "Control"] {
        let name = format!("org.bardo.Intents1.{interface}");
        let theirs = block(&declared, &name);
        let ours = block(&served, &name);
        assert_eq!(ours, theirs, "{name} is served as declared");
    }
}

/// The text of one `<interface name="...">` element.
fn block(xml: &str, name: &str) -> String {
    let start = xml
        .find(&format!("<interface name=\"{name}\">"))
        .unwrap_or_else(|| panic!("{name} missing"));
    let rest = &xml[start..];
    let end = rest.find("</interface>").expect("end") + "</interface>".len();
    rest[..end]
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_that_the_bus_cannot_carry_to_actiond_is_closed_not_a_hang() {
    let world = Box::pin(World::serving(mail_router(), everything_config())).await;
    let (everything, _keep) = world.client(&[EVERYTHING]).await;
    world.daemon().clone().close().await.expect("close");
    let reply = everything.call(IntentsRequest::ControlState).await;
    assert!(
        matches!(reply, Err(TransportError::Closed | TransportError::Bus(_))),
        "{reply:?}"
    );
}
