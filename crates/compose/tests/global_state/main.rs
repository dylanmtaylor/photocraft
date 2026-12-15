//! Tests that rewrite Compose's process-wide scratch store and clear the effect cache.

mod pattern_scratch_retry;
mod scratch_retry;

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The tests here configure the one process-wide scratch store and damage its file, so they take
/// turns.
static SCRATCH: Mutex<()> = Mutex::new(());

/// Takes the scratch store; a failed test that held it does not fail the next.
pub(crate) fn lock_scratch() -> MutexGuard<'static, ()> {
    SCRATCH.lock().unwrap_or_else(PoisonError::into_inner)
}
