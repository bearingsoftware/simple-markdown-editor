//! Shared by the MDEDIT-218 tests: a mutant that stops a loop making progress must fail a test in
//! seconds rather than hang it.

#![allow(clippy::panic)]

use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

/// Runs `work` on its own thread and fails the calling test if it has not returned in ten seconds.
/// A panic in `work` is re-raised here with its own message.
pub fn finishes_within<R: Send + 'static>(work: impl FnOnce() -> R + Send + 'static) -> R {
    let (sender, receiver) = channel();
    let handle = std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    match receiver.recv_timeout(Duration::from_secs(10)) {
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
