use smithay_client_toolkit::seat::keyboard::Keysym;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal = 0,
    Dotfiles = 1,
    Scripts = 2,
    Projects = 3,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Normal, Mode::Dotfiles, Mode::Scripts, Mode::Projects];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Normal => "1.NORMAL",
            Mode::Dotfiles => "2.DOTFILES",
            Mode::Scripts => "3.SCRIPTS",
            Mode::Projects => "4.PROJECTS",
        }
    }

    pub fn step(self, forward: bool) -> Self {
        let len = Self::ALL.len();
        let next = if forward {
            (self.index() + 1) % len
        } else {
            (self.index() + len - 1) % len
        };
        Self::ALL[next]
    }

    pub(crate) fn from_alt_key(keysym: Keysym) -> Option<Self> {
        match keysym {
            Keysym::_1 => Some(Mode::Normal),
            Keysym::_2 => Some(Mode::Dotfiles),
            Keysym::_3 => Some(Mode::Scripts),
            Keysym::_4 => Some(Mode::Projects),
            _ => None,
        }
    }
    pub(crate) fn from_ctrl_key(keysym: Keysym) -> Option<bool> {
        match keysym {
            Keysym::n | Keysym::N => Some(true),
            Keysym::p | Keysym::P => Some(false),
            _ => None,
        }
    }
}
