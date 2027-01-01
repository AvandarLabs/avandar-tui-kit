//! The stack of inline styles: each one is added to what surrounds it.

use avandar_tui_widgets::style::Role;
use ratatui::style::Modifier;

use crate::document::logical_line::PieceStyle;

/// The styles that are open, the innermost last.
#[derive(Default)]
pub struct InlineStyles {
    open: Vec<PieceStyle>,
}

impl InlineStyles {
    /// The style of text here.
    pub fn current(&self) -> PieceStyle {
        self.open.last().copied().unwrap_or_default()
    }

    /// Opens a style that takes `role`, if there is one, and adds `modifiers`.
    pub fn push(&mut self, role: Option<Role>, modifiers: Modifier) {
        let outer = self.current();
        self.open.push(PieceStyle {
            role: role.or(outer.role),
            style: outer.style.add_modifier(modifiers),
            is_code: false,
        });
    }

    /// Closes the innermost style.
    pub fn pop(&mut self) {
        self.open.pop();
    }

    /// The style of inline code here.
    pub fn code(&self) -> PieceStyle {
        PieceStyle {
            role: Some(Role::Info),
            is_code: true,
            ..self.current()
        }
    }
}
