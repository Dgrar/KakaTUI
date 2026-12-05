use color_eyre::Result;
mod agent;
mod app;
mod ui;

use ui::terminal::execute_tui;

use crate::app::App;
#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::default();
    color_eyre::install();
    execute_tui(&mut app).await
}
