use std::{io::stdout, time::Duration};

use color_eyre::Result;
use ratatui::{
    DefaultTerminal,
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture},
        execute,
    },
};

use tokio::sync::mpsc::UnboundedSender;

use crate::{
    agent::{agent::spawn_agent, worker::AgentRequest},
    app::{App, EventResult, events::drain_agent_events},
    ui::screens::chat::chat,
};

pub async fn execute_tui(app: &mut App) -> Result<()> {
    app.configure_textarea();
    let (tx, mut rx) = spawn_agent();
    app.agent_tx = Some(tx);
    color_eyre::install()?;

    let mut terminal = ratatui::init();
    execute!(stdout(), EnableMouseCapture)?;

    let res = render(&mut terminal, app, &mut rx);

    execute!(stdout(), DisableMouseCapture)?;
    ratatui::restore();

    res
}

pub fn render(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    rx: &mut tokio::sync::mpsc::UnboundedReceiver<crate::agent::worker::AgentEvent>,
) -> Result<()> {
    loop {
        drain_agent_events(app, rx);
        app.tick_reasoning();
        terminal.draw(|frame| chat(frame, app))?;
        if event::poll(Duration::from_millis(80))? {
            let mut processed = 0;

            loop {
                if let EventResult::Cancel = app.handle_events()? {
                    return Ok(());
                }

                processed += 1;
                if processed >= 64 || !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
    }
}
