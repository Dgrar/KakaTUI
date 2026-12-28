mod chat_view;
mod footer;
mod header;
mod input;
mod model_info;

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    text::Line,
};

use crate::{
    app::{ActivePopup, App},
    ui::screens::{
        bash_confirm::render_bash_confirm,
        commands::{
            help::render_help_window, mode::render_mode_window, models::render_models_window,
        },
        exam::create_exam_window, tool_questions::render_tool_questions,
    },
};

pub fn chat(frame: &mut Frame, app: &mut App) {
    let line_count = app.text_area.lines().len() as u16;
    let input_height = (line_count + 2).clamp(3, 8);

    let layout = Layout::default()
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

    header::render(app, layout[0], frame);
    model_info::render(app, layout[1], frame);
    chat_view::render(app, layout[2], frame);
    frame.render_widget(Line::default(), layout[3]);
    input::render(app, layout[4], frame);
    footer::render(app, layout[5], frame);

    match app.active_popup {
        ActivePopup::Help => render_help_window(frame),
        ActivePopup::Models => render_models_window(frame, app),
        ActivePopup::Mode => render_mode_window(frame, app),
        ActivePopup::Confirmation => render_bash_confirm(frame, app),
        ActivePopup::Questions => render_tool_questions(frame, app),
        ActivePopup::None => {}
    }

    if app.is_exam_active() {
        create_exam_window(frame, app);
    }
}
