use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};

use super::Patience;

/// Long enough that a busy test machine still answers in time.
const PLENTY: Duration = Duration::from_secs(20);
/// What a question that is held back is given.
const SHORT: Duration = Duration::from_millis(50);

/// A question that stays unanswered until something is sent, or the sender is dropped.
fn held(value: u8) -> (Sender<()>, impl FnOnce() -> Option<u8> + Send + 'static) {
    let (release, released) = mpsc::channel::<()>();
    let question = move || {
        let _released = released.recv();
        Some(value)
    };
    (release, question)
}

/// Asks until the helper of an earlier question is gone.
fn ask_until_free(patience: &Patience<u8>, value: u8) -> u8 {
    let until = Instant::now() + PLENTY;
    loop {
        if let Some(answer) = patience.ask(move || Some(value)) {
            return answer;
        }
        assert!(Instant::now() < until, "never free again");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn an_answer_in_time_is_given() {
    let patience = Patience::new(PLENTY);
    assert_eq!(patience.ask(|| Some(1)), Some(1));
    assert_eq!(patience.ask(|| Some(2)), Some(2));
    assert_eq!(patience.ask(|| None), None);
}

#[test]
fn a_late_answer_is_none_and_never_given_to_a_later_question() {
    let patience = Patience::new(SHORT);
    let (release, question) = held(1);
    assert_eq!(patience.ask(question), None);
    release.send(()).unwrap();
    assert_eq!(ask_until_free(&patience, 2), 2);
}

#[test]
fn while_a_question_is_stuck_no_other_one_is_asked() {
    let patience = Patience::new(SHORT);
    let (release, question) = held(1);
    assert_eq!(patience.ask(question), None);
    let asked = Arc::new(AtomicUsize::new(0));
    for _ in 0..3 {
        let asked = Arc::clone(&asked);
        let answer = patience.ask(move || {
            asked.fetch_add(1, Ordering::SeqCst);
            Some(2)
        });
        assert_eq!(answer, None);
    }
    assert_eq!(asked.load(Ordering::SeqCst), 0, "no second thread");
    drop(release);
    assert_eq!(ask_until_free(&patience, 3), 3);
}

#[test]
fn callers_at_the_same_time_each_get_their_own_answer() {
    let patience = Arc::new(Patience::new(PLENTY));
    let start = Arc::new(Barrier::new(4));
    let callers: Vec<_> = (0..4_u8)
        .map(|caller| {
            let (patience, start) = (Arc::clone(&patience), Arc::clone(&start));
            thread::spawn(move || {
                start.wait();
                patience.ask(move || Some(caller))
            })
        })
        .collect();
    for (caller, thread) in (0..4_u8).zip(callers) {
        assert_eq!(thread.join().unwrap(), Some(caller));
    }
}

#[test]
fn a_question_that_panics_answers_none_and_frees_the_desk() {
    let patience = Patience::new(PLENTY);
    assert_eq!(patience.ask(|| panic!("no activity")), None);
    assert_eq!(patience.ask(|| Some(2)), Some(2));
}
