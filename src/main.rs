use color_eyre::Result;
mod app;
mod ui;

use ui::ui::execute_tui;

use crate::app::app::App;

fn main() -> Result<()> {
    let mut app = App::default();

    execute_tui(&mut app)
}
