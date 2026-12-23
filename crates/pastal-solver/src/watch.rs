//! Budget, cancellation and progress.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use crate::layout::Spot;

/// How long to search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Budget {
    /// Moves per restart. The result can be reproduced.
    Moves(u64),
    /// Wall-clock time. The result depends on the speed of the computer and
    /// cannot be reproduced.
    Time(Duration),
}

type Listener<'a> = &'a (dyn Fn(f32, &[Spot]) + Sync);

pub(crate) struct Watch<'a> {
    budget: Budget,
    start: Instant,
    cancel: &'a AtomicBool,
    listener: Listener<'a>,
}

impl<'a> Watch<'a> {
    pub fn new(budget: Budget, cancel: &'a AtomicBool, listener: Listener<'a>) -> Self {
        Self {
            budget,
            start: Instant::now(),
            cancel,
            listener,
        }
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Whether this share of the budget is used up, or the run was cancelled.
    pub fn is_over(&self, moves: u64, share: f64) -> bool {
        self.cancelled()
            || match self.budget {
                Budget::Moves(limit) => moves as f64 >= limit as f64 * share,
                Budget::Time(limit) => self.start.elapsed() >= limit.mul_f64(share),
            }
    }

    pub fn report(&self, length: f32, spots: &[Spot]) {
        (self.listener)(length, spots);
    }
}
