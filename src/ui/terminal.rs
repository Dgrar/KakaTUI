use std::io::stdout;

use color_eyre::Result;
use ratatui::{
    DefaultTerminal,
    crossterm::{
        event::{DisableMouseCapture, EnableMouseCapture},
        execute,
    },
};

use crate::{
    app::{App, EventResult},
    ui::screens::chat::chat,
};

pub fn execute_tui(app: &mut App) -> Result<()> {
    app.configure_textarea();
    color_eyre::install()?;

    let mut terminal = ratatui::init();
    execute!(stdout(), EnableMouseCapture)?;

    let res = render(&mut terminal, app);

    execute!(stdout(), DisableMouseCapture)?;
    ratatui::restore();

    res
}

pub fn render(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    loop {
        terminal.draw(|frame| chat(frame, app))?;
        if let EventResult::Cancel = app.handle_events()? {
            break;
        }
    }
    Ok(())
}
