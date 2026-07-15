//! Core application state machine.
//!
//! Keeps state minimal and avoids heap allocations in hot paths.
//! All dynamic data is stored in small, pre-allocated buffers.

use std::path::PathBuf;

use crate::event::Event;
use crate::player::{PlayState, Player};

/// Application mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Normal,
    Quit,
}

/// Terminal dimensions.
#[derive(Debug, Clone, Copy)]
pub struct TermSize {
    pub cols: u16,
    pub rows: u16,
}

/// Top-level application state.
#[derive(Debug)]
pub struct App {
    pub mode: AppMode,
    pub term_size: TermSize,
    pub frame_count: u64,
    pub player: Player,
    #[allow(dead_code)]
    pub playlist: Vec<PathBuf>,
    /// Message to show in the status bar temporarily.
    pub status_msg: String,
    /// Scroll offset for flowing track title.
    pub scroll_offset: usize,
}

impl App {
    /// Creates a new app from an already-initialised player.
    pub fn new(cols: u16, rows: u16, player: Player, playlist: Vec<PathBuf>) -> Self {
        Self {
            mode: AppMode::Normal,
            term_size: TermSize { cols, rows },
            frame_count: 0,
            player,
            playlist,
            status_msg: String::new(),
            scroll_offset: 0,
        }
    }

    /// Process a single event. Returns `true` if the UI should redraw.
    pub fn handle_event(&mut self, event: &Event) -> bool {
        match event {
            Event::Key(key) => self.handle_key(key),
            Event::Resize(cols, rows) => {
                self.term_size.cols = *cols;
                self.term_size.rows = *rows;
                true
            }
            Event::Tick => {
                self.frame_count += 1;
                // Advance scroll when playing.
                if self.player.state() == PlayState::Playing {
                    self.scroll_offset += 1;
                }
                // Auto-advance to next track if current one finished.
                let changed = self.player.tick();
                if changed {
                    self.status_msg = format!(
                        "Now playing: {}",
                        self.player.current_track().map_or("?", |t| &t.name)
                    );
                }
                // Always redraw on tick so the display stays live.
                true
            }
            Event::Mouse(_) => false,
        }
    }

    fn set_status(&mut self, msg: String) {
        self.status_msg = msg;
    }

    fn handle_key(&mut self, key: &crossterm::event::KeyEvent) -> bool {
        use crossterm::event::{KeyCode, KeyEventKind};

        // Ignore release/repeat events — Windows sends both Press and Release.
        if key.kind != KeyEventKind::Press {
            return false;
        }

        match key.code {
            // ── Quit ───────────────────────────────────────
            KeyCode::Char('q') | KeyCode::Esc => {
                self.mode = AppMode::Quit;
                true
            }

            // ── Playback control ───────────────────────────
            KeyCode::Char(' ') => {
                self.player.toggle_pause();
                let state = self.player.state();
                self.set_status(match state {
                    PlayState::Playing => "▶ Playing".into(),
                    PlayState::Paused => "⏸ Paused".into(),
                    PlayState::Stopped => "⏹ Stopped".into(),
                });
                true
            }
            KeyCode::Right | KeyCode::Char('n') => {
                self.player.next();
                self.set_status(format!(
                    "▶ Now playing: {}",
                    self.player.current_track().map_or("?", |t| &t.name)
                ));
                true
            }
            KeyCode::Left | KeyCode::Char('p') => {
                self.player.previous();
                self.set_status(format!(
                    "▶ Now playing: {}",
                    self.player.current_track().map_or("?", |t| &t.name)
                ));
                true
            }

            // ── Volume ─────────────────────────────────────
            KeyCode::Up | KeyCode::Char('+') => {
                let v = (self.player.volume() * 10.0 + 1.0).clamp(0.0, 10.0) / 10.0;
                self.player.set_volume(v);
                self.set_status(format!("Volume: {:.0}%", v * 100.0));
                true
            }
            KeyCode::Down | KeyCode::Char('-') => {
                let v = (self.player.volume() * 10.0 - 1.0).clamp(0.0, 10.0) / 10.0;
                self.player.set_volume(v);
                self.set_status(format!("Volume: {:.0}%", v * 100.0));
                true
            }

            _ => false,
        }
    }

    /// Returns `true` once the application should exit.
    #[inline]
    pub fn is_quitting(&self) -> bool {
        self.mode == AppMode::Quit
    }
}
