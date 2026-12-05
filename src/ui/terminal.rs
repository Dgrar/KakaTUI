use std::{io::stdout, time::Duration};

use color_eyre::Result;
use ratatui::{
    DefaultTerminal,
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture},
        execute,
    },
};

use crate::{
    app::{App, EventResult},
    ui::screens::chat::chat,
};

pub async fn execute_tui(app: &mut App) -> Result<()> {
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
        if event::poll(Duration::from_millis(80))?
        //&& let EventResult::Cancel = app.handle_events()?
        {
            break;
        }
    }
    Ok(())
}
