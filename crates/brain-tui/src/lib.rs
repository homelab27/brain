//! TUI de Brain basada en Ratatui.

pub mod app;
pub mod event;
pub mod keymap;
pub mod markdown;
pub mod theme;
pub mod views;
pub mod worker;

use std::time::Duration;

use anyhow::Result;
use brain_storage::Storage;
use ratatui::crossterm::event::{self as terminal_event, Event};

pub use theme::ThemePreference;

#[derive(Debug, Clone)]
pub struct TuiOptions {
    pub default_brain: Option<String>,
    pub theme: ThemePreference,
    pub read_only: bool,
}

impl Default for TuiOptions {
    fn default() -> Self {
        Self {
            default_brain: None,
            theme: ThemePreference::Auto,
            read_only: false,
        }
    }
}

impl TuiOptions {
    pub fn new(default_brain: Option<String>, theme: ThemePreference, read_only: bool) -> Self {
        Self {
            default_brain,
            theme,
            read_only,
        }
    }
}

pub fn run(storage: Storage, options: TuiOptions) -> Result<()> {
    let (event_tx, event_rx) = std::sync::mpsc::channel();
    let cmd_tx = worker::spawn(storage, event_tx);

    let mut terminal = ratatui::init();
    let result = (|| {
        let mut app = app::App::new(
            cmd_tx,
            event_rx,
            theme::Theme::resolve(options.theme),
            options.read_only,
            options.default_brain.clone(),
        );
        loop {
            if app.dirty {
                terminal.draw(|frame| app.render(frame))?;
                app.dirty = false;
            }
            if terminal_event::poll(Duration::from_millis(33))? {
                match terminal_event::read()? {
                    Event::Key(key) => app.on_key(key),
                    Event::Resize(_, _) => app.dirty = true,
                    _ => {}
                }
            }
            while let Ok(event) = app.rx.try_recv() {
                app.update(event);
            }
            app.tick();
            if app.should_quit {
                return Ok(());
            }
        }
    })();
    ratatui::restore();
    result
}
