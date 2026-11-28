use crate::{
    app::app::{App, EventResult, MessageType},
    ui::screens::chat::chat,
};
use std::fmt::format;
use std::io::stdout;

use color_eyre::Result;
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::{
        event::{DisableMouseCapture, EnableMouseCapture},
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
    widgets::Paragraph,
};
pub fn execute_tui(app: &mut App) -> Result<()> {
    app.configure_textarea();
    color_eyre::install()?;
    enable_raw_mode()?;

    execute!(stdout(), EnterAlternateScreen, EnableMouseCapture)?;

    let mut terminal = ratatui::init();

    let res = render(&mut terminal, app);
    execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture)?;
    disable_raw_mode()?;
    ratatui::restore();

    res
}

pub fn render(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    loop {
        terminal.draw(|frame| chat(frame, app))?;
        if let EventResult::Cancell = app.handle_events()? {
            break;
        }
    }
    Ok(())
}

pub fn ui(frame: &mut Frame) {
    let paragraph = Paragraph::new("Hello Ratatui 🐭!");

    frame.render_widget(paragraph, frame.area());
}
