#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub enum ActivePopup {
    #[default]
    None,
    Help,
    Models,
    Mode,
    Confirmation,
    Questions,
}
