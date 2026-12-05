use serde::{Deserialize, Serialize};

#[derive(Debug, Default, PartialEq, Clone, Copy, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Build,
    Plan,
    Shell,
}

impl Mode {
    pub const COUNT: usize = 3;

    pub fn as_str_full(&self) -> &'static str {
        match self {
            Self::Build => "BUILD MODE · files can be modified",
            Self::Plan => "PLAN MODE · create your ultimate plan",
            Self::Shell => "SHELL · execute your command",
        }
    }

    pub fn change_to_next(&self) -> Mode {
        match self {
            Self::Build => Mode::Plan,
            Self::Plan => Mode::Build,
            Self::Shell => Mode::Build,
        }
    }

    pub fn from_index(index: usize) -> Option<Mode> {
        match index {
            0 => Some(Mode::Build),
            1 => Some(Mode::Plan),
            2 => Some(Mode::Shell),
            _ => None,
        }
    }
}
