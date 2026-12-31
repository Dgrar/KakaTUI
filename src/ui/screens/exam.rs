use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Margin},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Clear, List, ListItem, ListState, Padding, Paragraph, Wrap,
    },
};
use tui_big_text::{BigText, BigTextBuilder, PixelSize};

use crate::{
    app::{App, ExamAnswer, QuestionType},
    ui::{
        components::bottom_rect::bottom_rect,
        theme::{get_footed_color, get_grade_color},
    },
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

    let title = if question.question_type != QuestionType::Submit {
        Paragraph::new(format!(
            "{} {}/{}",
            question.question,
            app.question_index + 1,
            app.questions.len() - 1
        ))
        .style(Style::default().add_modifier(Modifier::BOLD))
    } else {
        Paragraph::new("Submit")
    };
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
                .0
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
                .0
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
                        Span::raw(option_text),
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

            let accent = get_footed_color(&app.mode);
            let input = if app.exam_short_input.is_empty() {
                Span::styled(
                    "(escribe tu respuesta)",
                    Style::default().fg(Color::DarkGray),
                )
            } else {
                Span::styled(
                    app.exam_short_input.as_str(),
                    Style::default().fg(accent).add_modifier(Modifier::BOLD),
                )
            };
            let answer_line = Paragraph::new(Line::from(vec![
                Span::styled("Respuesta: ", Style::default().fg(Color::DarkGray)),
                input,
                Span::styled("▌", Style::default().fg(accent)),
            ]))
            .wrap(Wrap { trim: true });
            frame.render_widget(answer_line, layout[2]);

            let footer_text = if app.exam_responder.is_some() {
                "Enter guardar y continuar · ←/→ cambiar pregunta · Ctrl+C cancelar turno"
            } else {
                "Esc to close"
            };
            let footer = Paragraph::new(Span::styled(
                footer_text,
                Style::default().fg(Color::DarkGray),
            ));

            frame.render_widget(footer, layout[3]);
        }
        QuestionType::Submit => {
            let submit_layout = Layout::default()
                .direction(Direction::Vertical)
                .flex(ratatui::layout::Flex::SpaceBetween)
                .constraints([
                    Constraint::Length(1),
                    Constraint::Length(4),
                    Constraint::Length(3),
                ])
                .margin(2)
                .split(rect);

            let submit_columns = Layout::default()
                .direction(Direction::Horizontal)
                .flex(ratatui::layout::Flex::SpaceBetween)
                .constraints([Constraint::Min(12), Constraint::Min(12)])
                .spacing(10)
                .horizontal_margin(6)
                .split(submit_layout[2]);

            let cancel_style = if app.popup_index == 0 {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::LightBlue)
            };
            let submit_style = if app.popup_index == 1 {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::LightBlue)
            };
            let button_submit = Paragraph::new(if app.current_grade.is_none() {
                "Submit"
            } else {
                "Continue"
            })
            .style(submit_style)
            .centered()
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(submit_style)
                    .padding(Padding::horizontal(1)),
            );

            if let Some(grade) = app.current_grade {
                let big_text = BigText::builder()
                    .pixel_size(tui_big_text::PixelSize::Quadrant)
                    .style(Style::default().fg(get_grade_color(grade)).bold())
                    .lines(vec![grade.to_string().into()])
                    .centered()
                    .build();

                frame.render_widget(big_text, submit_layout[1]);
            }

            if app.current_grade.is_none() {
                let button_cancel = Paragraph::new("Cancel")
                    .style(cancel_style)
                    .centered()
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .border_type(BorderType::Rounded)
                            .border_style(cancel_style)
                            .padding(Padding::horizontal(1)),
                    );

                frame.render_widget(button_cancel, submit_columns[0]);
            }
            frame.render_widget(
                button_submit,
                if app.current_grade.is_none() {
                    submit_columns[1]
                } else {
                    submit_layout[2].inner(Margin::new(20, 0))
                },
            );
        }
    }
}
