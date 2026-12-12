use crate::{
    agent::{
        actions::run_turn::{DEFAULT_MODEL, run_turn},
        context::{ContextInfo, build_user_content},
        response::AgentResponse,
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

const MAX_LOOP_ITERATIONS: usize = 10;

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
            context.push_user(build_user_content(&prompt, &context_files));

            let mut finished = false;
            for _ in 0..MAX_LOOP_ITERATIONS {
                let reply = run_turn(context, client).await?; // << propaga a handle_request
                if let Some(tool) = ToolArgs::from_tool_call(&reply).await {
                    let name = tool.name();
                    let label = tool.label();
                    context.push_tool_call(&name, reply);
                    let _ = eval_trans.send(AgentEvent::ToolCall(label));

                    match tool {
                        ToolArgs::Read {
                            path,
                            start_line,
                            end_line,
                        } => match read_file(root, path.clone(), start_line, end_line).await {
                            Ok(out) => {
                                context.push_tool_result(&name, out.for_agent.clone());

                                let _ = eval_trans.send(AgentEvent::ToolOutput(out.for_agent));
                            }
                            Err(e) => {
                                context.push_tool_result(&name, format!("Error: {e}"));
                                let _ = eval_trans.send(AgentEvent::ToolOutput(format!(
                                    "error al leer {path}: {e}"
                                )));
                            }
                        },
                        ToolArgs::Bash { cmd } => {
                            context.push_tool_result(&name, "bash no implementado".to_string());
                            let _ = eval_trans.send(AgentEvent::ToolOutput(format!(
                                "bash no implementado: {cmd}"
                            )));
                        }
                    }
                } else {
                    let response = AgentResponse::from_message(&reply)
                        .unwrap_or_else(|| AgentResponse::incomplete(reply.clone()));
                    context.push_agent(response.message.clone());

                    let _ = eval_trans.send(AgentEvent::Finished(AgentTurnOutput {
                        changes: vec![],
                        reply: response.message,
                        summary: "".to_string(),
                    }));

                    finished = true;
                    break;
                }
            }

            if !finished {
                let _ = eval_trans.send(AgentEvent::Error(format!(
                    "Se alcanzó el límite de {MAX_LOOP_ITERATIONS} iteraciones del bucle agéntico sin una respuesta final."
                )));
            }
        }
        AgentRequest::ChangeModel(_m) => { /* ... */ }

        _ => {}
    }
    Ok(())
}
