use std::{
    io::stdout,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use color_eyre::Result;
use ratatui::{
    DefaultTerminal,
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture},
        execute,
    },
};

use reqwest::Client;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    agent::{actions::judge_types::OpenRouterJudge, agent::spawn_agent, worker::AgentRequest},
    app::{App, EventResult, events::drain_agent_events, status::Status},
    ui::screens::chat::chat,
};

pub async fn execute_tui(app: &mut App) -> Result<()> {
    app.configure_textarea();
    let (tx, mut rx) = spawn_agent(OpenRouterJudge::new(
        Client::new(),
        "openrouter/free".to_string(),
    ));
    app.agent_tx = Some(tx);
    color_eyre::install()?;

    let mut terminal = ratatui::init();
    execute!(stdout(), EnableMouseCapture)?;

    let ctrl_c = Arc::new(AtomicBool::new(false));
    let ctrl_c_signal = Arc::clone(&ctrl_c);
    tokio::spawn(async move {
        loop {
            match tokio::signal::ctrl_c().await {
                Ok(()) => ctrl_c_signal.store(true, Ordering::SeqCst),
                Err(_) => break,
            }
        }
    });

    let res = render(&mut terminal, app, &mut rx, &ctrl_c);

    execute!(stdout(), DisableMouseCapture)?;
    ratatui::restore();

    res
}

pub fn render(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    rx: &mut tokio::sync::mpsc::UnboundedReceiver<crate::agent::worker::AgentEvent>,
    ctrl_c: &Arc<AtomicBool>,
) -> Result<()> {
    loop {
        drain_agent_events(app, rx);

        if ctrl_c.swap(false, Ordering::SeqCst) {
            if app.status != Status::Idle {
                if let Some(tx) = &app.turn_cancell_tx {
                    let _ = tx.send(true);
                }
                app.reset_exit_armed();
            } else if app.request_exit_from_signal() {
                return Ok(());
            }
        }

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
