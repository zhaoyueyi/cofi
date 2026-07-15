//! Audio playback engine using rodio::Player (0.22).
//!
//! Supports optional output device selection via
//! DeviceSinkBuilder::from_device().  rodio::Player provides
//! native play/pause/volume/stop without platform quirks.

use std::{fmt, fs::File, io::BufReader, path::PathBuf, time::Duration};

use cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, DeviceSinkBuilder, Player as RodioPlayer, Source};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    Playing,
    Paused,
    Stopped,
}

#[derive(Debug, Clone)]
pub struct TrackInfo {
    pub name: String,
    pub path: PathBuf,
    #[allow(dead_code)]
    pub duration: Option<Duration>,
}

pub struct Player {
    /// Must be kept alive for audio to work.
    mixer: rodio::MixerDeviceSink,
    /// High-level playback control.
    rodio_player: Option<RodioPlayer>,

    tracks: Vec<TrackInfo>,
    current_idx: usize,
    state: PlayState,
    volume: f32,
}

impl fmt::Debug for Player {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Player")
            .field("tracks", &self.tracks)
            .field("current_idx", &self.current_idx)
            .field("state", &self.state)
            .field("volume", &self.volume)
            .finish()
    }
}

impl Player {
    pub fn try_new(device_name: Option<&str>) -> Result<Self, Box<dyn std::error::Error>> {
        let host = cpal::default_host();

        let mixer = if let Some(name) = device_name {
            let lower = name.to_lowercase();
            let device = host
                .output_devices()?
                .find(|d| {
                    d.description()
                        .ok()
                        .map_or(false, |desc| desc.name().to_lowercase().contains(&lower))
                })
                .ok_or_else(|| format!("output device not found: {name}"))?;

            DeviceSinkBuilder::from_device(device)?.open_stream()?
        } else {
            DeviceSinkBuilder::open_default_sink()?
        };

        Ok(Self {
            mixer,
            rodio_player: None,
            tracks: Vec::new(),
            current_idx: 0,
            state: PlayState::Stopped,
            volume: 0.8,
        })
    }

    pub fn load_tracks(&mut self, paths: &[PathBuf]) {
        self.tracks = paths
            .iter()
            .map(|p| TrackInfo {
                name: p.file_stem().and_then(|s| s.to_str()).unwrap_or("?").into(),
                path: p.clone(),
                duration: None,
            })
            .collect();
        self.current_idx = 0;
        self.stop();
    }

    #[inline]
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }
    #[inline]
    pub fn current_track(&self) -> Option<&TrackInfo> {
        if self.tracks.is_empty() {
            None
        } else {
            self.tracks.get(self.current_idx)
        }
    }

    // ── Playback ──────────────────────────────────────────────

    pub fn play(&mut self) {
        match self.state {
            PlayState::Paused => {
                if let Some(ref player) = self.rodio_player {
                    player.play();
                }
                self.state = PlayState::Playing;
            }
            PlayState::Stopped => self.play_index(self.current_idx),
            PlayState::Playing => {}
        }
    }

    pub fn pause(&mut self) {
        if self.state != PlayState::Playing {
            return;
        }
        if let Some(ref player) = self.rodio_player {
            player.pause();
        }
        self.state = PlayState::Paused;
    }

    pub fn toggle_pause(&mut self) {
        match self.state {
            PlayState::Playing => self.pause(),
            PlayState::Paused | PlayState::Stopped => self.play(),
        }
    }

    pub fn stop(&mut self) {
        if let Some(ref player) = self.rodio_player {
            player.stop();
        }
        self.rodio_player = None;
        self.state = PlayState::Stopped;
    }

    pub fn next(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        self.play_index((self.current_idx + 1) % self.tracks.len());
    }

    pub fn previous(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        self.play_index((self.current_idx + self.tracks.len() - 1) % self.tracks.len());
    }

    pub fn set_volume(&mut self, vol: f32) {
        self.volume = vol.clamp(0.0, 1.0);
        if let Some(ref player) = self.rodio_player {
            player.set_volume(self.volume);
        }
    }

    #[inline]
    pub fn volume(&self) -> f32 {
        self.volume
    }
    #[inline]
    pub fn state(&self) -> PlayState {
        self.state
    }

    // ── Tick ──────────────────────────────────────────────────

    pub fn tick(&mut self) -> bool {
        if self.state != PlayState::Playing {
            return false;
        }
        if let Some(ref player) = self.rodio_player {
            if player.empty() && self.tracks.len() > 1 {
                self.next();
                return true;
            }
        }
        false
    }

    // ── Internals ─────────────────────────────────────────────

    fn play_index(&mut self, idx: usize) {
        if self.tracks.is_empty() {
            return;
        }
        self.current_idx = idx;

        if let Some(ref player) = self.rodio_player {
            player.stop();
        }

        let path = &self.tracks[idx].path;
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("[player] open: {path:?} – {e}");
                return;
            }
        };
        let source = match Decoder::new(BufReader::new(file)) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[player] decode: {path:?} – {e}");
                return;
            }
        };
        if let Some(ref mut t) = self.tracks.get_mut(idx) {
            t.duration = source.total_duration();
        }

        let player = RodioPlayer::connect_new(self.mixer.mixer());
        player.set_volume(self.volume);
        player.append(source);
        player.play();

        self.rodio_player = Some(player);
        self.state = PlayState::Playing;
    }
}

/// List available output devices to stdout.
pub fn list_devices() -> Result<(), Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let default = host.default_output_device();
    let default_name = default
        .as_ref()
        .and_then(|d| d.description().ok().map(|desc| desc.name().to_string()));

    println!("Output devices:");
    for d in host.output_devices()? {
        let name = d
            .description()
            .map(|desc| desc.name().to_string())
            .unwrap_or_else(|_| "?".into());
        let marker = if Some(&name) == default_name.as_ref() {
            " [default]"
        } else {
            ""
        };
        println!("  {name}{marker}");
    }
    Ok(())
}
