//! Asking something that may answer late or never, without ever waiting long or piling up
//! threads.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Where the one question that may be out stands.
enum Flight<T> {
    /// No question is out.
    Free,
    /// A question is out and its caller still waits.
    Awaited,
    /// A question is out that nobody waits for any more.
    GivenUp,
    /// The answer is here for the caller that waits.
    Answered(Option<T>),
}

/// The state shared with the thread that asks.
struct Desk<T> {
    flight: Mutex<Flight<T>>,
    changed: Condvar,
}

impl<T> Desk<T> {
    fn lock(&self) -> MutexGuard<'_, Flight<T>> {
        self.flight.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until `busy` is false or `until` has passed.
    fn wait<'desk>(
        &self,
        flight: MutexGuard<'desk, Flight<T>>,
        until: Instant,
        busy: impl Fn(&Flight<T>) -> bool,
    ) -> MutexGuard<'desk, Flight<T>> {
        let left = until.saturating_duration_since(Instant::now());
        self.changed
            .wait_timeout_while(flight, left, |flight| busy(flight))
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }
}

/// Delivers the answer when dropped, so a question that panics or never starts answers `None`.
struct Errand<T> {
    desk: Arc<Desk<T>>,
    answer: Option<T>,
}

impl<T> Errand<T> {
    /// Takes the whole errand to the thread, so it is delivered there and not before.
    fn run(mut self, question: impl FnOnce() -> Option<T>) {
        self.answer = question();
    }
}

impl<T> Drop for Errand<T> {
    fn drop(&mut self) {
        let mut flight = self.desk.lock();
        *flight = match *flight {
            Flight::Awaited => Flight::Answered(self.answer.take()),
            Flight::Free | Flight::GivenUp | Flight::Answered(_) => Flight::Free,
        };
        self.desk.changed.notify_all();
    }
}

/// Asks one question at a time on a helper thread, and waits for it only so long.
///
/// Every answer belongs to a question asked for its own caller, after that caller came. While
/// a question that was given up is still out, `ask` answers `None` at once.
pub(super) struct Patience<T> {
    wait: Duration,
    desk: Arc<Desk<T>>,
}

impl<T: Send + 'static> Patience<T> {
    /// Waits at most `wait` for each answer.
    pub(super) fn new(wait: Duration) -> Self {
        let desk = Desk {
            flight: Mutex::new(Flight::Free),
            changed: Condvar::new(),
        };
        Self {
            wait,
            desk: Arc::new(desk),
        }
    }

    /// The answer to `question`, or `None` when there is none in time.
    pub(super) fn ask(&self, question: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
        let until = Instant::now() + self.wait;
        if !self.take_turn(until) {
            return None;
        }
        self.send(question);
        self.collect(until)
    }

    /// Waits for an earlier caller to be done, and marks a question as out. False when one
    /// that was given up is still out, or the wait ran out.
    fn take_turn(&self, until: Instant) -> bool {
        let mut flight = self.desk.wait(self.desk.lock(), until, |flight| {
            matches!(flight, Flight::Awaited | Flight::Answered(_))
        });
        let free = matches!(*flight, Flight::Free);
        if free {
            *flight = Flight::Awaited;
        }
        free
    }

    /// Takes the answer to this caller's question, or gives the question up.
    fn collect(&self, until: Instant) -> Option<T> {
        let mut flight = self.desk.wait(self.desk.lock(), until, |flight| {
            matches!(flight, Flight::Awaited)
        });
        let answer = if let Flight::Answered(answer) = &mut *flight {
            let answer = answer.take();
            *flight = Flight::Free;
            answer
        } else {
            *flight = Flight::GivenUp;
            None
        };
        self.desk.changed.notify_all();
        answer
    }

    /// Starts the helper thread.
    fn send(&self, question: impl FnOnce() -> Option<T> + Send + 'static) {
        let errand = Errand {
            desk: Arc::clone(&self.desk),
            answer: None,
        };
        let started = std::thread::Builder::new().spawn(move || errand.run(question));
        if started.is_err() {
            log::warn!("the phone could not be asked");
        }
    }
}

#[cfg(test)]
mod tests;
