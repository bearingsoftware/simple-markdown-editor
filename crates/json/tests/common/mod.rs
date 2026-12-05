//! Shared by the MDEDIT-218 tests: a mutant that stops a loop making progress must fail a test in
//! seconds rather than hang it.

#![allow(clippy::panic, dead_code)]

use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

/// Runs `work` on its own thread and fails the calling test if it has not returned in five seconds.
/// A panic in `work` is re-raised here with its own message.
///
/// Five rather than ten: the inputs are tiny and finish in microseconds, and a lexer loop that
/// pushes a segment each time round allocates quickly while it waits.
pub fn finishes_within<R: Send + 'static>(work: impl FnOnce() -> R + Send + 'static) -> R {
    let (sender, receiver) = channel();
    let handle = std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    match receiver.recv_timeout(Duration::from_secs(5)) {
        Ok(value) => value,
        Err(RecvTimeoutError::Timeout) => {
            panic!("the analysis did not finish: a loop has stopped making progress")
        }
        Err(RecvTimeoutError::Disconnected) => match handle.join() {
            Err(payload) => std::panic::resume_unwind(payload),
            Ok(()) => panic!("the worker ended without a result"),
        },
    }
}
