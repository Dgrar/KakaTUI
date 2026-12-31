use color_eyre::eyre::{Error, eyre};
use tokio::sync::{mpsc::UnboundedSender, oneshot, watch};

use crate::{
    agent::{
        traits::Judge,
        worker::{AgentEvent, wait_for_cancel},
    },
    app::types::{ExamContext, ExamRequest, ExamResult, ExamSubmission, Veredict},
};

pub enum ExamOutcome {
    Completed(ExamResult),
    Unavailable(Error),
    Cancelled,
}

pub async fn run_blocking_exam<J>(
    judge: &mut J,
    eval_trans: &UnboundedSender<AgentEvent>,
    cancel_rx: &mut watch::Receiver<bool>,
    context: ExamContext,
    request: &ExamRequest,
) -> ExamOutcome
where
    J: Judge,
{
    let generate_result = tokio::select! {
        biased;
        _ = wait_for_cancel(cancel_rx) => return ExamOutcome::Cancelled,
        r = judge.generate_exam(&context, request) => r,
    };
    let spec = match generate_result {
        Ok(spec) => spec,
        Err(err) => return ExamOutcome::Unavailable(err),
    };

    let (exam_responder, exam_receiver) = oneshot::channel::<ExamSubmission>();
    if eval_trans
        .send(AgentEvent::AskExam {
            questions: spec.clone(),
            responder: exam_responder,
        })
        .is_err()
    {
        return ExamOutcome::Unavailable(eyre!("No se pudo enviar el examen a la TUI"));
    }

    let submission = match tokio::select! {
        biased;
        _ = wait_for_cancel(cancel_rx) => return ExamOutcome::Cancelled,
        r = exam_receiver => r,
    } {
        Ok(submission) => submission,
        Err(_) => {
            return ExamOutcome::Unavailable(eyre!(
                "La TUI cerró el examen sin enviar respuestas"
            ));
        }
    };

    let evaluate_result = tokio::select! {
        biased;
        _ = wait_for_cancel(cancel_rx) => return ExamOutcome::Cancelled,
        r = judge.evaluate_exam(&spec, &submission) => r,
    };

    match evaluate_result {
        Ok(result) => ExamOutcome::Completed(result),
        Err(err) => ExamOutcome::Unavailable(err),
    }
}

pub fn format_exam_result(result: &ExamResult) -> String {
    let mut text = format!(
        "Exam score: {:.1}/10 ({})\nFeedback: {}\n",
        result.score * 10.0,
        if result.passed { "passed" } else { "failed" },
        result.feedback
    );

    for (index, verdict) in result.verdicts.iter().enumerate() {
        let (points, detail) = match verdict {
            Veredict::Approved { reason, points } => (*points, reason.as_str()),
            Veredict::NeedsImprovement { feedback, points } => (*points, feedback.as_str()),
        };
        text.push_str(&format!("Q{}: {:.2} — {}\n", index + 1, points, detail));
    }

    text
}
