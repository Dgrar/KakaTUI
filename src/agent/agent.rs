use crate::{
    agent::{
        actions::run_turn::{DEFAULT_MODEL, run_turn},
        context::ContextInfo,
        tools::{read::read_file, tool::ToolArgs},
        traits::{CodingAgent, Judge},
        worker::{AgentEvent, AgentRequest},
    },
    app::types::AgentTurnOutput,
};
use color_eyre::{Result, eyre::eyre};
use reqwest::Client;
use std::path::{Path, PathBuf};
use std::result::Result::Ok;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

pub fn spawn_agent(/*agent:A */) -> (UnboundedSender<AgentRequest>, UnboundedReceiver<AgentEvent>)
/* where
    A: CodingAgent + Judge + Send + 'static,*/
{
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    // Camino TUI -> Worker
    let (req_trans, mut req_recept) = mpsc::unbounded_channel::<AgentRequest>();
    // Camino Worker -> TUI
    let (eval_trans, eval_recept) = mpsc::unbounded_channel::<AgentEvent>();

    tokio::spawn(async move {
        let client = Client::new();
        let mut context = ContextInfo::new(&root, DEFAULT_MODEL.to_string());
        while let Some(req) = req_recept.recv().await {
            if let Err(err) = handle_request(req, &eval_trans, &client, &root, &mut context).await {
                let _ = eval_trans.send(AgentEvent::Error(err.to_string()));
            }
        }
    });
    // Pasamos lo que necesita el TUI
    (req_trans, eval_recept)
}

async fn handle_request(
    req: AgentRequest,
    eval_trans: &UnboundedSender<AgentEvent>,
    client: &Client,
    root: &Path,
    context: &mut ContextInfo,
) -> Result<()> {
    match req {
        AgentRequest::RunTurn {
            prompt,
            context_files,
        } => {
            let _ = eval_trans.send(AgentEvent::Started);
            context.push_user(prompt);
            let reply = run_turn(context, client).await?; // << propaga a handle_request
            if let Some(tool) = ToolArgs::from_tool_call(&reply).await {
                let name = tool.name();
                context.push_tool_call(&name, reply);
                match tool {
                    ToolArgs::Read {
                        path,
                        start_line,
                        end_line,
                    } => {
                        let output = match read_file(root, path.clone(), start_line, end_line).await
                        {
                            Ok(out) => {
                                context.push_tool_result(&name, out.for_agent.clone());
                                out.for_agent
                            }
                            Err(e) => {
                                context.push_tool_result(&name, format!("Error: {e}"));
                                return Err(eyre!("Error al leer: {e}"));
                            }
                        };

                        let _ = eval_trans.send(AgentEvent::Finished(AgentTurnOutput {
                            changes: vec![],
                            reply: format!(
                                "Output: {output}, root: {}, path: {path}",
                                root.to_str().unwrap_or("None")
                            ),
                            summary: "".to_string(),
                        }));
                    }
                    ToolArgs::Bash { cmd: _ } => {
                        context.push_tool_result(name, "bash no implementado".to_string());
                    }
                }
            } else {
                context.push_agent(reply.clone());
                let _ = eval_trans.send(AgentEvent::Finished(AgentTurnOutput {
                    changes: vec![],
                    reply,
                    summary: "".to_string(),
                }));
            }
        }
        AgentRequest::ChangeModel(_m) => { /* ... */ }

        _ => {}
    }
    Ok(())
}
