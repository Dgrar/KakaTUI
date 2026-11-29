use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph},
};

use crate::{
    app::{App, ExamAnswer, QuestionType},
    ui::{components::bottom_rect::bottom_rect, theme::get_footed_color},
};

pub fn create_exam_window(frame: &mut Frame, app: &App) {
    let Some(question) = app.current_question() else {
        return;
    };

    let rect = bottom_rect(70, frame.area());
    frame.render_widget(Clear, rect);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(get_footed_color(&app.mode)));

    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(4),
            Constraint::Length(1),
        ])
        .spacing(1)
        .vertical_margin(1)
        .horizontal_margin(2)
        .split(inner);

    let title = Paragraph::new(format!(
        "{} {}/{}",
        question.question,
        app.question_index + 1,
        app.questions.len()
    ))
    .style(Style::default().add_modifier(Modifier::BOLD));
    frame.render_widget(title, layout[0]);

    let answer = app.current_answer();

    match &question.question_type {
        QuestionType::OneCorrect(options) => {
            let description = Paragraph::new("Elige la opción correcta");
            frame.render_widget(description, layout[1]);

            let answer_index = match answer {
                Some(ExamAnswer::OneAnswer(index)) => Some(*index),
                _ => None,
            };

            let items: Vec<ListItem> = options
                .iter()
                .enumerate()
                .map(|(index, option_text)| {
                    let is_selected = answer_index == Some(index);
                    let mark = if is_selected { "✔ " } else { "  " };

                    let line = Line::from(vec![
                        Span::styled(mark, Style::default().fg(Color::Green)),
                        Span::raw(option_text.as_str()),
                    ]);

                    ListItem::new(line)
                })
                .collect();

            let options_list = List::new(items)
                .highlight_style(Style::default().bg(Color::LightBlue))
                .highlight_symbol("> ");

            let mut list_state = ListState::default().with_selected(Some(app.popup_index));
            frame.render_stateful_widget(options_list, layout[2], &mut list_state);

            let footer = Paragraph::new(Span::styled(
                "Get at least 50% to pass · Esc to close",
                Style::default().fg(Color::DarkGray),
            ));

            frame.render_widget(footer, layout[3]);
        }
        QuestionType::MultipleElection(options) => {
            let description = Paragraph::new("Elige las opciones correctas");
            frame.render_widget(description, layout[1]);

            let selected: &[usize] = match answer {
                Some(ExamAnswer::MultipleElection(indices)) => indices.as_slice(),
                _ => &[],
            };

            let items: Vec<ListItem> = options
                .iter()
                .enumerate()
                .map(|(index, option_text)| {
                    let mark = if selected.contains(&index) {
                        "[x] "
                    } else {
                        "[ ] "
                    };

                    ListItem::new(Line::from(vec![
                        Span::styled(mark, Style::default().fg(Color::Green)),
                        Span::raw(option_text.as_str()),
                    ]))
                })
                .collect();

            let options_list = List::new(items).highlight_symbol("> ").highlight_style(
                Style::default()
                    .bg(Color::LightBlue)
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD),
            );

            let mut list_state = ListState::default().with_selected(Some(app.popup_index));
            frame.render_stateful_widget(options_list, layout[2], &mut list_state);

            let footer = Paragraph::new(Span::styled(
                "Get at least 50% to pass · Esc to close",
                Style::default().fg(Color::DarkGray),
            ));

            frame.render_widget(footer, layout[3]);
        }
        QuestionType::ShortAnswer => {
            let description = Paragraph::new("Responde con una oración corta");
            frame.render_widget(description, layout[1]);

            let footer = Paragraph::new(Span::styled(
                "Esc to close",
                Style::default().fg(Color::DarkGray),
            ));

            frame.render_widget(footer, layout[3]);
        }
    }
}
