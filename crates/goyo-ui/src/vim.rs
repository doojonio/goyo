//! Vim-style navigation state. Pure Rust (no GPUI types) so it is easy to test.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    /// Entered with `:`.
    Command,
    /// Entered with `/`.
    Search,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Command => "COMMAND",
            Self::Search => "SEARCH",
        }
    }

    /// The character shown in front of the status line (`:` / `/`).
    pub fn prompt(self) -> &'static str {
        match self {
            Self::Normal => "",
            Self::Command => ":",
            Self::Search => "/",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VimState {
    pub mode: Mode,
    pub selected: usize,
    item_count: usize,
}

impl VimState {
    pub fn new(item_count: usize) -> Self {
        Self {
            mode: Mode::Normal,
            selected: 0,
            item_count,
        }
    }

    pub fn move_down(&mut self) {
        if self.selected + 1 < self.item_count {
            self.selected += 1;
        }
    }

    pub fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    /// Handle a printable character. Returns `true` if the state changed.
    pub fn handle_char(&mut self, ch: &str) -> bool {
        if self.mode != Mode::Normal {
            return false;
        }
        match ch {
            "j" => self.move_down(),
            "k" => self.move_up(),
            ":" => self.mode = Mode::Command,
            "/" => self.mode = Mode::Search,
            _ => return false,
        }
        true
    }

    /// Handle a named key (`"escape"`, `"enter"`). Returns `true` if the state changed.
    pub fn handle_named_key(&mut self, key: &str) -> bool {
        match key {
            "escape" | "enter" if self.mode != Mode::Normal => {
                self.mode = Mode::Normal;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn j_and_k_move_selection_within_bounds() {
        let mut vim = VimState::new(3);
        vim.handle_char("k");
        assert_eq!(vim.selected, 0);
        vim.handle_char("j");
        vim.handle_char("j");
        vim.handle_char("j");
        assert_eq!(vim.selected, 2);
        vim.handle_char("k");
        assert_eq!(vim.selected, 1);
    }

    #[test]
    fn colon_and_slash_switch_modes_and_escape_returns() {
        let mut vim = VimState::new(3);
        assert!(vim.handle_char(":"));
        assert_eq!(vim.mode, Mode::Command);
        assert!(vim.handle_named_key("escape"));
        assert_eq!(vim.mode, Mode::Normal);

        assert!(vim.handle_char("/"));
        assert_eq!(vim.mode, Mode::Search);
        assert!(vim.handle_named_key("enter"));
        assert_eq!(vim.mode, Mode::Normal);
    }

    #[test]
    fn movement_is_ignored_outside_normal_mode() {
        let mut vim = VimState::new(3);
        vim.handle_char(":");
        assert!(!vim.handle_char("j"));
        assert_eq!(vim.selected, 0);
    }

    #[test]
    fn empty_list_never_moves() {
        let mut vim = VimState::new(0);
        vim.handle_char("j");
        vim.handle_char("k");
        assert_eq!(vim.selected, 0);
    }
}
