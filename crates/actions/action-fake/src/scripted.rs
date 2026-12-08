//! A scripted stand-in for the sheet that asks the person: it answers from a queue and records
//! what it was asked, so a test can assert call counts.

use action_core::{ConfirmAnswer, ConfirmEnd, ConfirmId, ConfirmRequest, Confirmer};
use std::collections::VecDeque;
use std::sync::Mutex;

fn locked<T: Clone>(m: &Mutex<T>) -> T {
    // A poisoned lock still holds the data a test wants to read.
    match m.lock() {
        Ok(g) => g.clone(),
        Err(p) => p.into_inner().clone(),
    }
}

fn with<T, R>(m: &Mutex<T>, f: impl FnOnce(&mut T) -> R) -> R {
    match m.lock() {
        Ok(mut g) => f(&mut g),
        Err(p) => f(&mut p.into_inner()),
    }
}

/// Whether a scripted confirmer answers at once or lets other work run first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pace {
    /// Answer in the same poll.
    #[default]
    Instant,
    /// Give way once after the request is shown, as a person's sheet would, so calls issued
    /// together are all waiting before the answer comes.
    Yielding,
}

/// A future that is pending once and then ready.
#[derive(Debug, Default)]
struct YieldOnce(bool);

impl std::future::Future for YieldOnce {
    type Output = ();
    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<()> {
        if self.0 {
            return std::task::Poll::Ready(());
        }
        self.0 = true;
        cx.waker().wake_by_ref();
        std::task::Poll::Pending
    }
}

/// Answers confirmations from a queue and records every request and cancel.
#[derive(Debug, Default)]
pub struct ScriptedConfirmer {
    pace: Pace,
    answers: Mutex<VecDeque<ConfirmAnswer>>,
    requests: Mutex<Vec<ConfirmRequest>>,
    cancelled: Mutex<Vec<ConfirmId>>,
}

impl ScriptedConfirmer {
    /// A confirmer that gives these answers in order, then dismisses.
    #[must_use]
    pub fn answering(answers: Vec<ConfirmAnswer>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            ..Self::default()
        }
    }

    /// As `answering`, but the answer comes only after other work has had a turn.
    #[must_use]
    pub fn yielding(answers: Vec<ConfirmAnswer>) -> Self {
        Self {
            pace: Pace::Yielding,
            ..Self::answering(answers)
        }
    }

    /// Every request shown.
    pub fn requests(&self) -> Vec<ConfirmRequest> {
        locked(&self.requests)
    }

    /// Forgets the queued answers and everything shown or withdrawn.
    pub fn clear(&self) {
        with(&self.answers, VecDeque::clear);
        with(&self.requests, Vec::clear);
        with(&self.cancelled, Vec::clear);
    }

    /// Every id withdrawn.
    pub fn cancelled(&self) -> Vec<ConfirmId> {
        locked(&self.cancelled)
    }
}

impl Confirmer for ScriptedConfirmer {
    async fn confirm(&self, request: ConfirmRequest) -> ConfirmAnswer {
        with(&self.requests, |r| r.push(request));
        if self.pace == Pace::Yielding {
            YieldOnce::default().await;
        }
        with(&self.answers, VecDeque::pop_front)
            .unwrap_or(ConfirmAnswer::Ended(ConfirmEnd::Dismissed))
    }

    async fn cancel(&self, id: &ConfirmId) {
        with(&self.cancelled, |c| c.push(id.clone()));
    }
}
