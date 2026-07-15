//! Minimal rendering layer.
//!
//! Allocates only what is necessary each frame and reuses internal
//! buffers where possible. The render path is kept as a single
//! short function to stay hot in the instruction cache.

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};

use crate::app::App;
use crate::player::PlayState;

/// Renders a single frame.
pub fn render(frame: &mut Frame, app: &App) {
    // ── Outer block with a title ──────────────────────────────
    let block = Block::default()
        .title(" lofi-player ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan))
        .style(Style::default().bg(Color::Black));

    let inner = block.inner(frame.area());
    frame.render_widget(block, frame.area());

    // ── Layout ────────────────────────────────────────────────
    let chunks = Layout::vertical([
        Constraint::Length(1), // status bar
        Constraint::Length(3), // now-playing info
        Constraint::Min(0),    // center
        Constraint::Length(2), // footer
    ])
    .split(inner);

    render_status_bar(frame, chunks[0], app);
    render_now_playing(frame, chunks[1], app);
    render_center(frame, chunks[2]);
    render_footer(frame, chunks[3], app);
}

/// Top line: key hints on the left, status message on the right.
fn render_status_bar(frame: &mut Frame, area: Rect, app: &App) {
    let left = vec![Span::styled(
        format!(" {} tracks ", app.player.track_count()),
        Style::default().fg(Color::DarkGray),
    )];

    let right = if app.status_msg.is_empty() {
        let state = match app.player.state() {
            PlayState::Playing => " ▶ Playing",
            PlayState::Paused => " ⏸ Paused",
            PlayState::Stopped => " ⏹ Stopped",
        };
        vec![Span::styled(state, Style::default().fg(Color::Green))]
    } else {
        vec![Span::styled(
            &app.status_msg,
            Style::default().fg(Color::Yellow),
        )]
    };

    let mut spans: Vec<Span> = left;
    spans.push(Span::raw("  ·  "));
    spans.extend(right);
    let line = Line::from(spans);
    frame.render_widget(
        Paragraph::new(line).style(Style::default().bg(Color::Black)),
        area,
    );
}

/// Now-playing: flowing title when playing, static when paused/stopped.
fn render_now_playing(frame: &mut Frame, area: Rect, app: &App) {
    let is_playing = matches!(app.player.state(), PlayState::Playing);

    let track_name = app
        .player
        .current_track()
        .map_or("(no track)".to_string(), |t| t.name.clone());

    // Build the flowing banner.
    let banner = format!("  ///  正在播放：{track_name}  ///  ");
    let banner_width = banner.chars().count();
    let area_width = area.width as usize;

    let title_line = if is_playing {
        // Always flowing when playing — collect enough chars to fill area,
        // repeat as needed for seamless loop.
        let chars: Vec<char> = banner.chars().collect();
        let total = chars.len().max(1);
        let offset = (app.scroll_offset / 2) % total;
        let slice: String = chars.iter().cycle().skip(offset).take(area_width).collect();
        Line::from(Span::styled(slice, Style::default().fg(Color::Cyan).bold()))
    } else {
        // Static, center-aligned.
        let pad = " ".repeat(area_width.saturating_sub(banner_width) / 2);
        let line = format!("{pad}{banner}");
        Line::from(Span::styled(line, Style::default().fg(Color::Green)))
    };

    // Volume bar.
    let vol = app.player.volume();
    let vol_bar = format!("{:─>10}", "█".repeat((vol * 10.0) as usize));
    let vol_line = Line::from(vec![
        Span::styled("Vol ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            &vol_bar,
            Style::default().fg(if vol > 0.0 {
                Color::Green
            } else {
                Color::DarkGray
            }),
        ),
        Span::styled(
            format!(" {:.0}%", vol * 100.0),
            Style::default().fg(Color::DarkGray),
        ),
    ]);

    frame.render_widget(
        Paragraph::new(vec![title_line, vol_line]).style(Style::default().bg(Color::Black)),
        area,
    );
}

/// Empty center area – future home of visualiser / playlist.
fn render_center(frame: &mut Frame, area: Rect) {
    let text = vec![
        Line::from(Span::styled(
            "Welcome to lofi-player",
            Style::default().fg(Color::White).bold(),
        )),
        Line::from(Span::raw("")),
        Line::from(Span::styled(
            "A minimal, high-performance lo-fi music player",
            Style::default().fg(Color::Gray),
        )),
    ];

    let paragraph = Paragraph::new(text)
        .alignment(Alignment::Center)
        .style(Style::default().bg(Color::Black))
        .wrap(Wrap { trim: true });

    frame.render_widget(paragraph, area);
}

/// Footer keyboard shortcut hints.
fn render_footer(frame: &mut Frame, area: Rect, _app: &App) {
    let text = Line::from(vec![
        Span::styled(" [SPACE] play/pause ", Style::default().fg(Color::Cyan)),
        Span::styled(" | ", Style::default().fg(Color::DarkGray)),
        Span::styled(" [←/→] prev/next  ", Style::default().fg(Color::Cyan)),
        Span::styled(" | ", Style::default().fg(Color::DarkGray)),
        Span::styled(" [+/-] volume   ", Style::default().fg(Color::Cyan)),
        Span::styled(" | ", Style::default().fg(Color::DarkGray)),
        Span::styled(" [q] quit ", Style::default().fg(Color::Cyan)),
    ]);

    frame.render_widget(
        Paragraph::new(text)
            .alignment(Alignment::Center)
            .style(Style::default().bg(Color::Black)),
        area,
    );
}
