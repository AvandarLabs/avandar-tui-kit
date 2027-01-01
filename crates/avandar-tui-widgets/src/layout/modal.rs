//! One place for the window that is on top.

#[cfg(test)]
mod tests;

/// At most one modal, owned by one field of the app.
///
/// `M` is the app's enum of modals.
///
/// ```
/// use avandar_tui_widgets::layout::ModalHost;
///
/// enum Modal {
///     Help,
///     Rename(String),
/// }
///
/// let mut host = ModalHost::new();
/// assert!(host.open(Modal::Rename("notes".to_owned())).is_ok());
/// // Nothing is lost when a second one asks to open.
/// assert!(host.open(Modal::Help).is_err());
/// assert!(matches!(host.close(), Some(Modal::Rename(name)) if name == "notes"));
/// assert!(!host.is_open());
/// ```
#[derive(Debug, Clone)]
pub struct ModalHost<M> {
    modal: Option<M>,
}

impl<M> ModalHost<M> {
    /// A host with nothing open.
    #[must_use]
    pub const fn new() -> Self {
        Self { modal: None }
    }

    /// Whether a modal is open, and so takes every key.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.modal.is_some()
    }

    /// The open modal.
    #[must_use]
    pub const fn modal(&self) -> Option<&M> {
        self.modal.as_ref()
    }

    /// The open modal, to hand it a key.
    #[must_use]
    pub const fn modal_mut(&mut self) -> Option<&mut M> {
        self.modal.as_mut()
    }

    /// Open `modal` when nothing is open.
    ///
    /// # Errors
    ///
    /// Gives `modal` back when another one is open.
    pub fn open(&mut self, modal: M) -> Result<(), M> {
        if self.is_open() {
            return Err(modal);
        }
        self.modal = Some(modal);
        Ok(())
    }

    /// Open `modal` whatever is open, and return what was.
    pub const fn replace(&mut self, modal: M) -> Option<M> {
        self.modal.replace(modal)
    }

    /// Close and return what was open. The app may act on it with its whole
    /// state in hand and [`replace`](Self::replace) it afterwards.
    pub const fn close(&mut self) -> Option<M> {
        self.modal.take()
    }
}

impl<M> Default for ModalHost<M> {
    fn default() -> Self {
        Self::new()
    }
}
