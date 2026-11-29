#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub enum Status {
    #[default]
    Idle,
    Working,
    Examining,
    Correcting,
}

impl Status {
    pub fn as_str_full(&self) -> &'static str {
        match self {
            Self::Examining => "EXAM LOCK · respond to keep building",
            Self::Idle => "IDLE · start building now",
            Self::Working => "WORKING · your agent is working",
            Self::Correcting => "CORRECTING · Your exam is being corrected",
        }
    }
}
