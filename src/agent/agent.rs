use crate::{
    agent::{
        actions::{
            judge_action::{ExamOutcome, format_exam_result, run_blocking_exam},
            run_turn::{DEFAULT_MODEL, OpenRouterCodingAgent},
        },
        context::{ContextInfo, build_user_content},
        response::AgentResponse,
        tools::{
            read::read_file,
            shell::{execute_command, is_auto_approved},
            tool::ToolArgs,
            write::write_file,
        },
        traits::{CodingAgent, Judge},
        worker::{
            AgentEvent, AgentRequest, QuestionAnswerType, to_response_string, wait_for_cancel,
        },
    },
    app::types::{AgentTurnOutput, ExamContext, ExamRequest, FileChange},
};
use color_eyre::{Result, eyre::eyre};
use reqwest::Client;
use std::result::Result::Ok;
use std::{
    fmt::format,
    path::{Path, PathBuf},
};
use tokio::sync::oneshot;
use tokio::sync::{
    mpsc::{self, UnboundedReceiver, UnboundedSender},
    watch,
};

const MAX_LOOP_ITERATIONS: usize = 10;

pub fn spawn_agent<J>(judge: J) -> (UnboundedSender<AgentRequest>, UnboundedReceiver<AgentEvent>)
where
    J: Judge + Send + 'static,
{
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    // Camino TUI -> Worker
    let (req_trans, mut req_recept) = mpsc::unbounded_channel::<AgentRequest>();
    // Camino Worker -> TUI
    let (eval_trans, eval_recept) = mpsc::unbounded_channel::<AgentEvent>();

    tokio::spawn(async move {
        let client = Client::new();
        let mut coding_agent = OpenRouterCodingAgent;
        let mut judge = judge;
        let mut context = ContextInfo::new(&root, DEFAULT_MODEL.to_string());
        while let Some(req) = req_recept.recv().await {
            if let Err(err) = handle_request(
                req,
                &eval_trans,
                &client,
                &mut coding_agent,
                &mut judge,
                &root,
                &mut context,
            )
            .await
            {
                let _ = eval_trans.send(AgentEvent::Error(err.to_string()));
            }
        }
    });
    // Pasamos lo que necesita el TUI
    (req_trans, eval_recept)
}

async fn handle_request<A, J>(
    req: AgentRequest,
    eval_trans: &UnboundedSender<AgentEvent>,
    client: &Client,
    coding_agent: &mut A,
    judge: &mut J,
    root: &Path,
    context: &mut ContextInfo,
) -> Result<()>
where
    A: CodingAgent,
    J: Judge,
{
    let _ = judge;

    match req {
        AgentRequest::RunTurn {
            prompt,
            context_files,
            mut cancel_rx,
        } => {
            let _ = eval_trans.send(AgentEvent::Started);
            context.push_user(build_user_content(&prompt, &context_files));
            let mut finished = false;
            let mut cancelled = false;
            let mut pending_tool: Option<String> = None;
            let mut turn_changes: Vec<FileChange> = Vec::new();

            'turn: for _ in 0..MAX_LOOP_ITERATIONS {
                if *cancel_rx.borrow() {
                    cancelled = true;
                    break;
                }

                let reply = tokio::select! {
                    biased;
                    _ = wait_for_cancel(&mut cancel_rx) => { cancelled = true; break 'turn; }
                    r = coding_agent.run_turn(context, client, eval_trans) => r?,
                };

                if let Some(tool) = ToolArgs::from_tool_call(&reply).await {
                    let name = tool.name();
                    let label = tool.label();
                    context.push_tool_call(&name, reply);
                    let _ = eval_trans.send(AgentEvent::ToolCall(label));
                    pending_tool = Some(name.clone());
                    match tool {
                        ToolArgs::Read {
                            path,
                            start_line,
                            end_line,
                        } => match read_file(root, path.clone(), start_line, end_line).await {
                            Ok(out) => {
                                context.push_tool_result(&name, out.for_agent.clone());

                                let _ = eval_trans.send(AgentEvent::ToolOutput(out.for_tui));
                            }
                            Err(e) => {
                                context.push_tool_result(&name, format!("Error: {e}"));
                                let _ = eval_trans.send(AgentEvent::ToolOutput(format!(
                                    "error al leer {path}: {e}"
                                )));
                            }
                        },
                        ToolArgs::Shell {
                            cmd,
                            args,
                            timeout_secs,
                        } => {
                            let formated_command = format!("{} {}", cmd, args.join(" "));

                            if is_auto_approved(&cmd, &args) {
                                tokio::select! {biased; _=wait_for_cancel(&mut cancel_rx) => {cancelled=true; break 'turn} out =execute_command(cmd, &args, timeout_secs) => {match out{
                                    Ok(out) => {
                                        context.push_tool_result(&name, out.for_agent.clone());
                                        let _ =
                                            eval_trans.send(AgentEvent::ToolOutput(out.for_tui));
                                    }
                                    Err(e) => {
                                        context.push_tool_result(&name, format!("Error {e}"));

                                        let _ = eval_trans.send(AgentEvent::Error(format!(
                                            "Error al ejecutar el comando {formated_command} : {e}"
                                        )));
                                    }
                                }}}
                            } else {
                                let (tx, rx) = oneshot::channel::<bool>();

                                let _ = eval_trans.send(AgentEvent::AskConfirmation {
                                    command: formated_command.clone(),
                                    responder: tx,
                                });

                                match rx.await {
                                    Ok(true) => {
                                        tokio::select! {biased; _=wait_for_cancel(&mut cancel_rx) => {cancelled=true; break 'turn} out =execute_command(cmd, &args, timeout_secs) => {match out{
                                            Ok(out) => {
                                                context.push_tool_result(&name, out.for_agent.clone());
                                                let _ =
                                                    eval_trans.send(AgentEvent::ToolOutput(out.for_tui));
                                            }
                                            Err(e) => {
                                                context.push_tool_result(&name, format!("Error {e}"));

                                                let _ = eval_trans.send(AgentEvent::Error(format!(
                                                    "Error al ejecutar el comando {formated_command} : {e}"
                                                )));
                                            }
                                        }}}
                                    }
                                    Ok(false) | Err(_) => {
                                        context.messages.push(
                                            super::context::ChatMessage::ToolResult {
                                                name,
                                                content: "The user has not allowed the command"
                                                    .to_string(),
                                            },
                                        );
                                        continue;
                                    }
                                }
                            }
                        }
                        ToolArgs::Write { path, content } => {
                            match write_file(root, path.clone(), content).await {
                                Ok(out) => {
                                    context.push_tool_result(&name, out.for_agent.clone());
                                    turn_changes.push(FileChange {
                                        path: path.clone(),
                                        diff: String::new(),
                                        summary: out.for_agent.clone(),
                                    });
                                    let _ = eval_trans.send(AgentEvent::ToolOutput(out.for_agent));
                                }
                                Err(e) => {
                                    context.push_tool_result(&name, format!("Error {e}"));
                                    let _ = eval_trans.send(AgentEvent::Error(format!(
                                        "Error al escribir {path}: {e}"
                                    )));
                                }
                            }
                        }
                        ToolArgs::Questions { questions } => {
                            let (tx, rx) = oneshot::channel();
                            let titles = questions.iter().map(|q| q.title.clone()).collect();
                            let _ = eval_trans.send(AgentEvent::AskToolQuestions {
                                questions,
                                responder: tx,
                            });

                            tokio::select! {
                                biased;
                                _ = wait_for_cancel(&mut cancel_rx) => {
                                    cancelled = true;
                                    break 'turn;
                                }
                                answer = rx => match answer {
                                    Ok(QuestionAnswerType::responses(answers)) => {
                                        context.push_tool_result(
                                            name,
                                            to_response_string(titles, answers),
                                        );
                                        pending_tool = None;
                                    }
                                    Ok(QuestionAnswerType::cancell) => {
                                        context.push_tool_result(
                                            name,
                                            "Cancelled by user".to_string(),
                                        );
                                        pending_tool = None;
                                    }
                                    Err(e) => {
                                        let _ = eval_trans
                                            .send(AgentEvent::Error(format!("Error: {e}")));
                                    }
                                }
                            }
                        }
                        ToolArgs::CreateExam {
                            reason,
                            topic,
                            question_count,
                        } => {
                            let request = ExamRequest {
                                reason,
                                topic,
                                question_count: question_count.unwrap_or(3),
                            };
                            let exam_context = ExamContext {
                                prompt_summary: prompt.clone(),
                                changes: turn_changes.clone(),
                            };

                            match run_blocking_exam(
                                judge,
                                eval_trans,
                                &mut cancel_rx,
                                exam_context,
                                &request,
                            )
                            .await
                            {
                                ExamOutcome::Completed(result) => {
                                    let status = if result.passed { "passed" } else { "failed" };
                                    let _ = eval_trans.send(AgentEvent::ToolOutput(format!(
                                        "Exam: {:.1}/10 {}",
                                        result.score * 10.0,
                                        status
                                    )));
                                    context.push_tool_result(&name, format_exam_result(&result));
                                    pending_tool = None;
                                }
                                ExamOutcome::Unavailable(err) => {
                                    let _ = eval_trans.send(AgentEvent::ToolOutput(format!(
                                        "Exam unavailable: {err}"
                                    )));
                                    context
                                        .push_tool_result(&name, format!("Exam unavailable: {err}"));
                                    pending_tool = None;
                                }
                                ExamOutcome::Cancelled => {
                                    cancelled = true;
                                    break 'turn;
                                }
                            }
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

            if cancelled {
                if let Some(name) = pending_tool {
                    context.push_tool_result(&name, "Cancelled by user");
                }
                let _ = eval_trans.send(AgentEvent::Cancelled);
            } else if !finished {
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
