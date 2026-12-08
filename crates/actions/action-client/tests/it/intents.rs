//! `Intents` sends the request it is asked for and reads only the reply that request gets.

use action_client::{ClientError, Intents, Transport, TransportError};
use action_core::*;
use action_vocab::{ActionRef, Args, CallRequest, Origin, TargetValue};
use action_wire::{IntentsReply, IntentsRequest, Member, WireRefusal};
use permission_core::DenyCode;
use provenance::{ActionName, AppName};
use std::collections::VecDeque;
use std::sync::Mutex;

/// A transport that answers from a script and remembers what it was asked.
struct Scripted {
    replies: Mutex<VecDeque<Result<IntentsReply, TransportError>>>,
    seen: Mutex<Vec<IntentsRequest>>,
}

impl Scripted {
    fn answering(replies: Vec<Result<IntentsReply, TransportError>>) -> Self {
        Self {
            replies: Mutex::new(replies.into()),
            seen: Mutex::new(vec![]),
        }
    }
}

impl Transport for Scripted {
    #[expect(
        clippy::unused_async_trait_impl,
        reason = "the trait method is async; this impl has nothing to wait for"
    )]
    async fn call(&self, request: IntentsRequest) -> Result<IntentsReply, TransportError> {
        self.seen.lock().expect("lock").push(request);
        self.replies
            .lock()
            .expect("lock")
            .pop_front()
            .unwrap_or(Err(TransportError::Closed))
    }
}

fn call() -> CallRequest {
    CallRequest {
        action: ActionRef {
            app: AppName::parse("org.bardo.Mail").expect("app"),
            name: ActionName::parse("mail.thread.archive").expect("action"),
        },
        target: TargetValue::Nothing,
        args: Args::new(),
        origin: Origin::Launcher,
    }
}

#[tokio::test]
async fn perform_sends_the_call_and_keeps_the_calls_own_refusal_apart_from_a_refused_request() {
    let denied = IntentsReply::Performed(Box::new(Err(CallRefusal::Denied(DenyCode::NeedsUser))));
    let intents = Intents::over(Scripted::answering(vec![
        Ok(denied),
        Ok(IntentsReply::Refused(WireRefusal::NotAllowed)),
    ]));
    let first = intents.perform(call(), None).await.expect("a reply");
    assert_eq!(first, Err(CallRefusal::Denied(DenyCode::NeedsUser)));
    let second = intents.perform(call(), None).await;
    assert_eq!(second, Err(ClientError::Refused(WireRefusal::NotAllowed)));
}

/// A script the test keeps a handle on.
struct Shared(std::sync::Arc<Scripted>);

impl Transport for Shared {
    async fn call(&self, request: IntentsRequest) -> Result<IntentsReply, TransportError> {
        self.0.call(request).await
    }
}

#[tokio::test]
async fn the_request_the_router_sees_is_the_one_asked_for() {
    let transport = std::sync::Arc::new(Scripted::answering(vec![
        Ok(IntentsReply::Done),
        Ok(IntentsReply::Done),
    ]));
    let intents = Intents::over(Shared(std::sync::Arc::clone(&transport)));
    let scope = provenance::SpaceScope::Any;
    intents.resume(scope.clone()).await.expect("resumed");
    intents
        .halt(scope.clone(), HaltCause::StopKey)
        .await
        .expect("halted");
    let seen = transport.seen.lock().expect("lock");
    assert_eq!(
        *seen,
        [
            IntentsRequest::ControlResume {
                scope: scope.clone()
            },
            IntentsRequest::ControlHalt {
                scope,
                cause: HaltCause::StopKey
            },
        ]
    );
    assert_eq!(seen[0].member(), Member::ControlResume);
    assert_eq!(seen[1].member(), Member::ControlHalt);
}

#[tokio::test]
async fn a_reply_of_the_wrong_kind_is_unexpected() {
    let intents = Intents::over(Scripted::answering(vec![Ok(IntentsReply::Done)]));
    let got = intents.kill_switch().await;
    assert_eq!(got, Err(ClientError::Unexpected));
}

#[tokio::test]
async fn a_transport_failure_is_a_transport_error() {
    let intents = Intents::over(Scripted::answering(vec![Err(TransportError::Closed)]));
    let got = intents.resume(provenance::SpaceScope::Any).await;
    assert_eq!(got, Err(ClientError::Transport(TransportError::Closed)));
}

#[tokio::test]
async fn a_transport_that_cannot_watch_gives_the_end_alone() {
    use action_client::PerformEvent;
    let ended = Box::new(Err(CallRefusal::Denied(DenyCode::NeedsUser)));
    let intents = Intents::over(Scripted::answering(vec![
        Ok(IntentsReply::Performed(ended.clone())),
        Ok(IntentsReply::Refused(WireRefusal::NotAllowed)),
        Ok(IntentsReply::Done),
    ]));
    let mut watch = intents
        .perform_watched(call(), None)
        .await
        .expect("a watch");
    assert_eq!(watch.next().await, Ok(PerformEvent::Done(ended)));
    assert_eq!(
        watch.next().await,
        Err(ClientError::Transport(TransportError::Closed)),
        "nothing follows the end"
    );
    let mut refused = intents
        .perform_watched(call(), None)
        .await
        .expect("a watch");
    assert_eq!(
        refused.next().await,
        Err(ClientError::Refused(WireRefusal::NotAllowed))
    );
    let mut wrong = intents
        .perform_watched(call(), None)
        .await
        .expect("a watch");
    assert_eq!(wrong.next().await, Err(ClientError::Unexpected));
}
