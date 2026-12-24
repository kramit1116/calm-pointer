//! Records where the pointer is while the dot is followed. A thread of its own, because window timers are too coarse.

use calm::{Point, setup};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// The dot waits when the mouse has been still this long.
const PATIENCE: Duration = Duration::from_millis(1500);

#[derive(Default)]
struct Shared {
    /// Time on the dot's clock, which stands while the hand does.
    at: AtomicU64,
    stop: AtomicBool,
    reports: Mutex<Vec<(u64, Point)>>,
}

pub struct Recorder {
    shared: Arc<Shared>,
    join: Option<JoinHandle<()>>,
}

impl Recorder {
    /// `middle` is the middle of the dot's way, on the screen. Positions are kept relative to it.
    pub fn start(middle: (i32, i32)) -> Self {
        let shared = Arc::new(Shared::default());
        let theirs = Arc::clone(&shared);
        let join = thread::spawn(move || record(&theirs, middle));
        Self { shared, join: Some(join) }
    }

    pub fn clock(&self) -> u64 {
        self.shared.at.load(Relaxed)
    }

    pub fn done(&self) -> bool {
        self.clock() >= setup::FOLLOW_MS
    }

    pub fn finish(mut self) -> Vec<(u64, Point)> {
        self.stop();
        self.shared.reports.lock().map(|mut r| std::mem::take(&mut *r)).unwrap_or_default()
    }

    fn stop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop();
    }
}

fn record(shared: &Shared, middle: (i32, i32)) {
    // SAFETY: asks for a finer clock and gives it back below.
    unsafe { timeBeginPeriod(1) };
    let (mut last, mut moved, mut was) = (Instant::now(), None::<Instant>, None);
    // Added up whole: rounding each step down to milliseconds would slow the clock, and so speed up the beat.
    let mut spent = Duration::ZERO;
    let mut at = 0;
    while !shared.stop.load(Relaxed) && at < setup::FOLLOW_MS {
        thread::sleep(Duration::from_millis(calm::TICK_MS));
        let now = Instant::now();
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY: writes one POINT.
        unsafe { GetCursorPos(&mut p) };
        if was.is_some_and(|w| w != (p.x, p.y)) {
            moved = Some(now);
        }
        was = Some((p.x, p.y));
        if moved.is_some_and(|m| now - m < PATIENCE) {
            spent += now - last;
            at = spent.as_millis() as u64;
            shared.at.store(at, Relaxed);
            if let Ok(mut reports) = shared.reports.lock() {
                reports.push((at, [f64::from(p.x - middle.0), f64::from(p.y - middle.1)]));
            }
        }
        last = now;
    }
    // SAFETY: matches the call above.
    unsafe { timeEndPeriod(1) };
}
