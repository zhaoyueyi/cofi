//! lofi-player – minimal, high-performance TUI music player.
//!
//! Design principles:
//!   - Single-threaded, lock-free.
//!   - Event polling sleeps when idle.
//!   - Small binary (LTO + panic=abort + strip).

#![forbid(unsafe_code)]

mod app;
mod event;
mod player;
mod ui;

use std::{io::stdout, path::PathBuf, process};

use clap::Parser;
use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};

use app::App;
use event::poll_events;
use player::Player;

/// A minimal, high-performance lo-fi music player for the terminal.
#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    /// Directory to scan for audio files.
    #[arg(short, long, default_value = "audio")]
    dir: PathBuf,

    /// Initial volume (0.0 – 1.0).
    #[arg(short, long, default_value = "0.8")]
    volume: f32,

    /// Audio output device (substring match).  Uses system default if not set.
    #[arg(short = 'D', long)]
    device: Option<String>,

    /// List available output devices and exit.
    #[arg(long)]
    list: bool,
}

/// Scan `dir` for supported audio files.
fn find_audio_files(dir: &PathBuf) -> Vec<PathBuf> {
    let audio_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut files = Vec::new();

    if let Ok(entries) = std::fs::read_dir(&audio_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            match path.extension().and_then(|e| e.to_str()) {
                Some("mp3" | "wav" | "flac" | "ogg" | "m4a") => {
                    files.push(path);
                }
                _ => {}
            }
        }
    }

    files.sort();
    files
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();

    // ── --list: print devices and exit ────────────────────────
    if args.list {
        if let Err(e) = player::list_devices() {
            eprintln!("error listing devices: {e}");
            process::exit(1);
        }
        return Ok(());
    }

    // ── Scan audio directory ──────────────────────────────────
    let playlist = find_audio_files(&args.dir);

    // ── Initialise audio player ───────────────────────────────
    let mut player = Player::try_new(args.device.as_deref()).map_err(|e| {
        std::io::Error::new(std::io::ErrorKind::Other, format!("audio init failed: {e}"))
    })?;
    player.load_tracks(&playlist);
    player.set_volume(args.volume.clamp(0.0, 1.0));

    // ── Terminal setup ─────────────────────────────────────────
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    // ── Initialise app state ───────────────────────────────────
    let size = terminal.size()?;
    let mut app = App::new(size.width, size.height, player, playlist);

    if app.player.track_count() > 0 {
        app.player.play();
    }

    let mut events = Vec::with_capacity(8);

    // ── Main loop ──────────────────────────────────────────────
    while !app.is_quitting() {
        poll_events(&mut events);

        let mut need_redraw = false;
        for ev in &events {
            need_redraw |= app.handle_event(ev);
        }

        if need_redraw {
            terminal.draw(|f| ui::render(f, &app))?;
        }
    }

    // ── Teardown ───────────────────────────────────────────────
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())
}
