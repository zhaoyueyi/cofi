//! Low-overhead non-blocking event handling.
//!
//! Uses crossterm's polling mechanism to avoid busy-waiting,
//! keeping CPU usage at near-zero when idle.

use std::time::Duration;

use crossterm::event::{self, Event as CrosstermEvent, KeyEvent, MouseEvent};

/// Configurable tick rate for the event loop.
const TICK_RATE: Duration = Duration::from_millis(50);

/// Events the main loop processes.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A key was pressed.
    Key(KeyEvent),
    /// A mouse event occurred.
    Mouse(MouseEvent),
    /// Terminal resize.
    Resize(u16, u16),
    /// Internal tick for frame updates.
    Tick,
}

/// Drains all pending events from the terminal, blocking up to `TICK_RATE`.
///
/// This design coalesces events into a single batch per frame,
/// avoiding excessive wake-ups and keeping power usage minimal.
pub fn poll_events(out: &mut Vec<Event>) {
    out.clear();

    // Block for at most one tick interval waiting for the first event.
    if !event::poll(TICK_RATE).unwrap_or(false) {
        out.push(Event::Tick);
        return;
    }

    // Drain all buffered events (non-blocking after the first poll).
    loop {
        match event::read() {
            Ok(CrosstermEvent::Key(key)) => out.push(Event::Key(key)),
            Ok(CrosstermEvent::Mouse(mouse)) => out.push(Event::Mouse(mouse)),
            Ok(CrosstermEvent::Resize(w, h)) => out.push(Event::Resize(w, h)),
            Ok(_) => {}
            Err(_) => break,
        }

        // Non-blocking check for more events.
        if !event::poll(Duration::ZERO).unwrap_or(false) {
            break;
        }
    }

    if out.is_empty() {
        out.push(Event::Tick);
    }
}
