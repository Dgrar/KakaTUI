use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
};

use crate::{
    app::App,
    ui::{components::centered_rect::centered_rect, theme::get_footed_color},
};

pub fn render_tool_questions(frame: &mut Frame, app: &App) {
    if app.tool_questions.is_empty() {
        return;
    }

    let on_review = app.tool_question_on_review();
    let rect = centered_rect(70, 55, frame.area());
    frame.render_widget(Clear, rect);

    let accent = get_footed_color(&app.mode);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(accent))
        .title(if on_review {
            " Resumen "
        } else {
            " Preguntas del agente "
        });
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .spacing(0)
        .vertical_margin(1)
        .horizontal_margin(2)
        .split(inner);

    let answered_count = app
        .tool_question_answers
        .iter()
        .filter(|answer| answer.is_some())
        .count();

    if on_review {
        render_review(frame, app, accent, &layout[0], &layout[1], &layout[2], &layout[3], &layout[4], answered_count);
        return;
    }

    let Some(question) = app.current_tool_question() else {
        return;
    };

    let progress = Paragraph::new(format!(
        "Pregunta {} de {} · Respondidas: {}/{}",
        app.tool_question_index + 1,
        app.tool_questions.len(),
        answered_count,
        app.tool_questions.len()
    ))
    .style(Style::default().fg(Color::DarkGray));
    frame.render_widget(progress, layout[0]);

    let title = Paragraph::new(question.title.as_str())
        .style(Style::default().add_modifier(Modifier::BOLD))
        .wrap(Wrap { trim: true });
    frame.render_widget(title, layout[1]);

    if app.tool_question_editing_other {
        let input = if app.tool_question_other_input.is_empty() {
            Span::styled("(escribe tu respuesta)", Style::default().fg(Color::DarkGray))
        } else {
            Span::styled(
                app.tool_question_other_input.as_str(),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )
        };
        let custom = Paragraph::new(Line::from(vec![
            Span::styled("Escribe tu respuesta: ", Style::default().fg(Color::DarkGray)),
            input,
            Span::styled("▌", Style::default().fg(accent)),
        ]));
        frame.render_widget(custom, layout[2]);
    }

    let option_count = app.tool_question_option_count(question);
    let current_answer = app
        .tool_question_answers
        .get(app.tool_question_index)
        .and_then(|answer| answer.as_deref());
    let custom_answer = app
        .tool_question_custom_answers
        .get(app.tool_question_index)
        .and_then(|answer| answer.as_deref())
        .filter(|answer| !answer.is_empty());

    let items: Vec<ListItem> = (0..option_count)
        .map(|index| {
            let is_other = app.tool_question_is_other_option(question, index);
            let label = if is_other {
                match custom_answer {
                    Some(custom) => format!("Other: {custom}"),
                    None => app.tool_question_option_label(question, index),
                }
            } else {
                app.tool_question_option_label(question, index)
            };
            let is_answered = if is_other {
                custom_answer.is_some() || current_answer == Some(label.as_str())
            } else {
                current_answer == Some(label.as_str())
            };
            let mark = if is_answered { "✔ " } else { "  " };

            let line = Line::from(vec![
                Span::styled(
                    format!("{}. ", index + 1),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(mark, Style::default().fg(Color::Green)),
                Span::raw(label),
            ]);
            ListItem::new(line)
        })
        .collect();

    let options = List::new(items).highlight_symbol("> ").highlight_style(
        Style::default()
            .bg(accent)
            .fg(Color::Black)
            .add_modifier(Modifier::BOLD),
    );
    let selected = Some(
        app.tool_question_option_index
            .min(option_count.saturating_sub(1)),
    );
    let mut list_state = ListState::default().with_selected(selected);
    frame.render_stateful_widget(options, layout[3], &mut list_state);

    let footer_text = if app.tool_question_editing_other {
        "Enter confirmar · Esc volver"
    } else {
        "↑/↓ navegar · Enter responder · ←/→ pregunta · Esc cancelar"
    };
    let footer = Paragraph::new(footer_text).style(Style::default().fg(Color::DarkGray));
    frame.render_widget(footer, layout[4]);
}

fn render_review(
    frame: &mut Frame,
    app: &App,
    accent: Color,
    progress_area: &ratatui::layout::Rect,
    title_area: &ratatui::layout::Rect,
    custom_area: &ratatui::layout::Rect,
    list_area: &ratatui::layout::Rect,
    footer_area: &ratatui::layout::Rect,
    answered_count: usize,
) {
    let _ = custom_area;

    let progress = Paragraph::new(format!(
        "Resumen · Respondidas: {}/{}",
        answered_count,
        app.tool_questions.len()
    ))
    .style(Style::default().fg(Color::DarkGray));
    frame.render_widget(progress, *progress_area);

    let title = Paragraph::new("Revisa tus respuestas")
        .style(Style::default().add_modifier(Modifier::BOLD))
        .wrap(Wrap { trim: true });
    frame.render_widget(title, *title_area);

    let mut items: Vec<ListItem> = app
        .tool_questions
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let custom = app
                .tool_question_custom_answers
                .get(index)
                .and_then(|answer| answer.as_deref())
                .filter(|answer| !answer.is_empty());
            let answer = app
                .tool_question_answers
                .get(index)
                .and_then(|answer| answer.as_deref());
            let (mark, answer_text, answer_style) = match (custom, answer) {
                (Some(custom), _) => (
                    "✔ ",
                    format!("Other: {custom}"),
                    Style::default().fg(accent),
                ),
                (None, Some(answer)) => ("✔ ", answer.to_string(), Style::default().fg(accent)),
                (None, None) => (
                    "  ",
                    "(sin responder)".to_string(),
                    Style::default().fg(Color::DarkGray),
                ),
            };

            let line = Line::from(vec![
                Span::styled(
                    format!("{}. ", index + 1),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(mark, Style::default().fg(Color::Green)),
                Span::styled(question.title.as_str(), Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(" → "),
                Span::styled(answer_text, answer_style),
            ]);
            ListItem::new(line)
        })
        .collect();

    items.push(
        ListItem::new(Line::from(vec![
            Span::styled("» ", Style::default().fg(accent)),
            Span::styled("Enviar respuestas", Style::default().add_modifier(Modifier::BOLD)),
        ])),
    );

    let options = List::new(items).highlight_symbol("> ").highlight_style(
        Style::default()
            .bg(accent)
            .fg(Color::Black)
            .add_modifier(Modifier::BOLD),
    );
    let selected = Some(
        app.tool_question_option_index
            .min(app.tool_questions.len()),
    );
    let mut list_state = ListState::default().with_selected(selected);
    frame.render_stateful_widget(options, *list_area, &mut list_state);

    let footer = Paragraph::new("↑/↓ elegir · Enter editar/enviar · ← volver · Esc cancelar")
        .style(Style::default().fg(Color::DarkGray));
    frame.render_widget(footer, *footer_area);
}
