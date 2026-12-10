//! music21's `common.objects`, as far as it is not about Python objects.

use std::time::{Duration, Instant};

/// music21's `Timer`: how long since it was started, or, once stopped, how
/// long it ran.
///
/// ```
/// use music21::common::objects::Timer;
///
/// let mut timer = Timer::new();
/// timer.stop();
/// assert_eq!(timer.elapsed(), timer.elapsed());
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Timer {
    started: Instant,
    ran: Option<Duration>,
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}

impl Timer {
    /// A timer started now.
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            ran: None,
        }
    }
}
