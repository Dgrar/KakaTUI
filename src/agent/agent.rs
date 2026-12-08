use color_eyre::eyre::{Ok, Result};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::{
    agent::{
        actions::run_turn::run_turn,
        traits::{CodingAgent, Judge},
        worker::{AgentEvent, AgentRequest},
    },
    app::types::AgentTurnOutput,
};

pub fn spawn_agent(/*agent:A */) -> (UnboundedSender<AgentRequest>, UnboundedReceiver<AgentEvent>)
/* where
    A: CodingAgent + Judge + Send + 'static,*/
{
    // Camino TUI -> Worker
    let (req_trans, mut req_recept) = mpsc::unbounded_channel::<AgentRequest>();
    // Camino Worker -> TUI
    let (eval_trans, eval_recept) = mpsc::unbounded_channel::<AgentEvent>();

    tokio::spawn(async move {
        while let Some(req) = req_recept.recv().await {
            if let Err(err) = handle_request(req, &eval_trans).await {
                let _ = eval_trans.send(AgentEvent::Error(err.to_string()));
            }
        }
    });
    // Pasamos lo que necesita el TUI
    (req_trans, eval_recept)
}

async fn handle_request(req: AgentRequest, eval_trans: &UnboundedSender<AgentEvent>) -> Result<()> {
    match req {
        AgentRequest::RunTurn {
            prompt,
            context_files,
        } => {
            let _ = eval_trans.send(AgentEvent::Started);
            let reply = run_turn(prompt, context_files).await?; // << propaga a handle_request
            let _ = eval_trans.send(AgentEvent::Finished(AgentTurnOutput {
                changes: vec![],
                reply,
                summary: "".to_string(),
            }));
        }
        AgentRequest::ChangeModel(_m) => { /* ... */ }
        _ => {}
    }
    Ok(())
}
