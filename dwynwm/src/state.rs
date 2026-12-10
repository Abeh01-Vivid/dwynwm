//! Centralized compositor state.
//!
//! Calloop passes a single mutable reference to this state through the event
//! loop. Keeping it centralized avoids shared pointers and synchronization
//! between event sources.

use std::time::{Duration, Instant};

use calloop::LoopSignal;

/// Top-level compositor state.
#[derive(Debug)]
pub struct Dwynwm {
    start_time: Instant,
    loop_signal: LoopSignal,
    exit_requested: bool,
}

impl Dwynwm {
    /// Creates the state for a compositor run.
    pub fn new(loop_signal: LoopSignal) -> Self {
        Self {
            start_time: Instant::now(),
            loop_signal,
            exit_requested: false,
        }
    }

    /// Returns how long the compositor has been running.
    pub fn uptime(&self) -> Duration {
        self.start_time.elapsed()
    }

    /// Requests a clean shutdown of the event loop.
    pub fn request_exit(&mut self) {
        self.exit_requested = true;
        self.loop_signal.stop();
    }

    /// Returns whether a shutdown has been requested.
    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }
}
