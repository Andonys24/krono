mod app;
mod cli;
mod input;
mod selection;
mod ui;

use std::{
    io::{self, Stdout},
    time::Instant,
};

use clap::Parser;
use crossterm::{
    event::{self, Event},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};

use crate::{app::App, cli::CliArgs, input::map_key};

/// Mantener a terminal en modo TUI
struct TerminalSession {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalSession {
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        if let Err(err) = execute!(stdout, EnterAlternateScreen) {
            let _ = disable_raw_mode();
            return Err(err);
        }

        let backend = CrosstermBackend::new(stdout);
        let mut session = Self {
            terminal: Terminal::new(backend)?,
        };
        session.terminal.clear()?;
        Ok(session)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(self.terminal.backend_mut(), LeaveAlternateScreen);
        let _ = self.terminal.show_cursor();
    }
}

fn install_panic_hook() {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        original_hook(panic_info);
    }));
}

fn run_loop(session: &mut TerminalSession, app: &mut App) -> io::Result<()> {
    let mut last_tick = Instant::now();

    while !app.should_quit {
        session.terminal.draw(|frame| app.render(frame))?;

        let timeout = app.refresh_interval.saturating_sub(last_tick.elapsed());

        if event::poll(timeout)?
            && let Event::Key(key) = event::read()?
            && let Some(action) = map_key(key, app.input_mode)
            && app.handle_action(action)
        {
            last_tick = Instant::now();
        }

        if !app.should_quit && last_tick.elapsed() >= app.refresh_interval {
            app.tick();
            last_tick = Instant::now();
        }
    }

    Ok(())
}

fn main() -> io::Result<()> {
    let args = CliArgs::parse();
    install_panic_hook();

    let mut app = App::new(args.refresh_interval());
    let mut session = TerminalSession::enter()?;

    run_loop(&mut session, &mut app)
}
