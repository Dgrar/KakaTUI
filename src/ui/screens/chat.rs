use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, Padding, Paragraph, Wrap},
};

use crate::{
    app::app::{ActivePopup, App, Mode},
    ui::{
        components::command_popup::render_command_popup,
        screens::commands::{
            help::render_help_window, mode::render_mode_window, models::render_models_window,
        },
        theme::{self, get_message_style},
    },
};

pub fn chat(frame: &mut Frame, app: &mut App) {
    let line_count = app.text_area.lines().len() as u16;
    let input_height = (line_count + 2).clamp(3, 8);
    let master_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(input_height),
            Constraint::Length(1),
        ])
        .split(frame.area());

    let block = Block::default();
    create_header(app, master_layout[0], frame);
    create_model_info(app, master_layout[1], frame);
    create_chat_view(app, master_layout[2], frame);
    frame.render_widget(Line::default(), master_layout[3]);
    create_text_window(app, master_layout[4], frame);
    create_footer(app, master_layout[5], frame);

    match app.active_popup {
        ActivePopup::Help => render_help_window(frame),
        ActivePopup::Models => render_models_window(frame, app),
        ActivePopup::Mode => render_mode_window(frame, app),
        _ => {}
    }
}

fn create_header(app: &App, master_layout: Rect, frame: &mut Frame) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(10), Constraint::Min(1)])
        .spacing(2)
        .split(master_layout);

    let mascot = vec![
        Line::from(vec![
            Span::raw("  "),
            Span::styled("▗▄█", Style::default().fg(Color::Yellow)),
        ]),
        Line::from(vec![
            Span::styled(" ▗▄██", Style::default().fg(Color::White)),
            Span::styled(
                "▸",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  ·"),
        ]),
        Line::from(vec![
            Span::raw("  "),
            Span::styled("▀ ▀", Style::default().fg(Color::DarkGray)),
        ]),
    ];

    let info = vec![
        Line::from(vec![
            Span::styled("KakaTUI", Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(" v0.1.0", Style::default().fg(Color::DarkGray)),
        ]),
        Line::from(Span::styled(
            "~/kakatui · main", // Falta que cambie segun el repositorio actual
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(Span::styled(
            app.status.as_str_full(),
            Style::default().fg(Color::DarkGray),
        )),
    ];

    frame.render_widget(Paragraph::new(mascot), cols[0]);
    frame.render_widget(Paragraph::new(info), cols[1]);
}

fn create_model_info(app: &App, master_layout: Rect, frame: &mut Frame) {
    let line = Line::from(Span::styled(
        format!("|   Using {} · /models", app.current_model),
        Style::default().fg(Color::DarkGray),
    ));

    frame.render_widget(Paragraph::new(line), master_layout);
}

fn create_chat_view(app: &mut App, master_layout: Rect, frame: &mut Frame) {
    let width = master_layout.width as usize;

    let lines: Vec<Line<'_>> = app
        .messages
        .iter()
        .flat_map(|message| {
            let style = get_message_style(&message.message_type);

            let mut msg_lines: Vec<Line<'_>> = textwrap::wrap(&message.content, width)
                .into_iter()
                .map(|wrapped_line| {
                    let padded = format!("{:<width$}", wrapped_line, width = width);
                    Line::from(vec![
                        Span::styled("> ", Style::default().dark_gray()),
                        Span::from(padded),
                    ])
                    .style(style)
                })
                .collect();

            msg_lines.push(Line::default());
            msg_lines
        })
        .collect();

    let paragraph = Paragraph::new(lines).block(Block::default().padding(Padding::right(2)));

    let total_lines = paragraph.line_count(master_layout.width) as u16;
    app.max_scroll = total_lines.saturating_sub(master_layout.height);

    if app.auto_scroll {
        app.scroll_y = app.max_scroll;
    } else {
        app.scroll_y = app.scroll_y.min(app.max_scroll);
    }

    let paragraph = paragraph.scroll((app.scroll_y, 0));
    frame.render_widget(paragraph, master_layout);
}

fn create_text_window(app: &mut App, master_layout: Rect, frame: &mut Frame) {
    let max_visible_lines = 6;
    let total_lines = app.text_area.lines().len();

    let mut block = Block::default()
        .borders(Borders::TOP.union(Borders::BOTTOM))
        .border_type(BorderType::Plain)
        .border_style(Style::default().fg(Color::White));

    if total_lines > max_visible_lines {
        let hidden_lines = total_lines - max_visible_lines;
        block = block.title_bottom(
            Line::from(Span::styled(
                format!(" +{} líneas ", hidden_lines),
                Style::default().fg(Color::DarkGray),
            ))
            .right_aligned(),
        );
    }

    let inner_area = block.inner(master_layout);
    frame.render_widget(block, master_layout);

    let [prompt_area, text_area_rect] =
        Layout::horizontal([Constraint::Length(2), Constraint::Min(1)]).areas(inner_area);

    let prompt_symbol = Paragraph::new(Span::styled(
        match app.mode {
            Mode::Build | Mode::Plan => "> ",
            Mode::Shell => "$  ",
        },
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD),
    ));
    frame.render_widget(prompt_symbol, prompt_area);

    app.text_area.set_block(Block::default());
    frame.render_widget(&app.text_area, text_area_rect);
    render_command_popup(app, master_layout, frame);
}

fn create_footer(app: &App, master_layout: Rect, frame: &mut Frame) {
    let line = Line::from(vec![
        Span::styled(
            format!("|    {} ", app.mode.as_str_full()),
            Style::default().fg(theme::get_footed_color(&app.mode)),
        ),
        Span::styled("  (tab)", Style::default().fg(Color::DarkGray)),
    ]);

    frame.render_widget(Paragraph::new(line), master_layout);
}
