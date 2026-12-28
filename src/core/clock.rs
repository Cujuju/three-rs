//! Port of `three.js/src/core/Clock.js`.

use crate::utils::time::now_ms;

/// `Clock` — three.js deprecated it in r183 in favour of
/// [`Timer`](super::Timer), and still exports it. Prefer `Timer`: here
/// [`get_elapsed_time`](Self::get_elapsed_time) reads the clock and so shortens
/// the next [`get_delta`](Self::get_delta).
#[derive(Clone, Debug)]
pub struct Clock {
    /// `clock.autoStart` — whether the first
    /// [`get_delta`](Self::get_delta) starts the clock.
    pub auto_start: bool,
    /// `clock.startTime`, in milliseconds on `performance.now()`'s origin.
    pub start_time: f64,
    /// `clock.oldTime` — the last time the clock was read, in milliseconds.
    pub old_time: f64,
    /// `clock.elapsedTime` — how long the clock has run, in seconds.
    pub elapsed_time: f64,
    /// `clock.running`.
    pub running: bool,
}

impl Default for Clock {
    /// `new Clock()` — `autoStart` is on.
    fn default() -> Self {
        Self::new(true)
    }
}

impl Clock {
    /// `new Clock( autoStart )`, with three.js' deprecation warning.
    pub fn new(auto_start: bool) -> Self {
        eprintln!("THREE.Clock: This module has been deprecated. Please use THREE.Timer instead.");
        Self {
            auto_start,
            start_time: 0.0,
            old_time: 0.0,
            elapsed_time: 0.0,
            running: false,
        }
    }

    /// `Clock.start()` — also resets the elapsed time.
    pub fn start(&mut self) {
        self.start_time = now_ms();
        self.old_time = self.start_time;
        self.elapsed_time = 0.0;
        self.running = true;
    }

    /// `Clock.stop()` — also turns [`auto_start`](Self::auto_start) off, so
    /// only [`start`](Self::start) runs the clock again.
    pub fn stop(&mut self) {
        self.get_elapsed_time();
        self.running = false;
        self.auto_start = false;
    }

    /// `Clock.getElapsedTime()` — seconds the clock has run.
    pub fn get_elapsed_time(&mut self) -> f64 {
        self.get_delta();
        self.elapsed_time
    }

    /// `Clock.getDelta()` — seconds since the clock was last read.
    pub fn get_delta(&mut self) -> f64 {
        if self.auto_start && !self.running {
            self.start();
            return 0.0;
        }

        if !self.running {
            return 0.0;
        }

        let new_time = now_ms();
        let diff = (new_time - self.old_time) / 1000.0;
        self.old_time = new_time;
        self.elapsed_time += diff;
        diff
    }
}
