//! Tabs with ids that never repeat, and the one row they are drawn on.

use ratatui::layout::Size;
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::draw::LinesWidget;
use crate::error::WidgetsError;
use crate::style::theme::Theme;
use crate::style::width::WidthLimit;

mod strip;
#[cfg(test)]
mod tests;

use strip::TabStrip;

/// An id for a tab. A `TabId` is never given out twice by one [`TabIds`], so
/// keep one for the whole app.
///
/// An event that arrives late for a closed tab finds no tab with its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(u64);

/// Gives out tab ids.
#[derive(Debug, Default)]
pub struct TabIds {
    num_issued: u64,
}

impl TabIds {
    /// A source that has given out none.
    #[must_use]
    pub const fn new() -> Self {
        Self { num_issued: 0 }
    }

    /// An id no tab has had.
    ///
    /// # Errors
    ///
    /// `TabIdsExhausted` after the last one. No id is ever used twice.
    pub fn issue(&mut self) -> Result<TabId, WidgetsError> {
        let id = TabId(self.num_issued);
        self.num_issued = self
            .num_issued
            .checked_add(1)
            .ok_or(WidgetsError::TabIdsExhausted)?;
        Ok(id)
    }
}

/// One tab. `I` is the app's id: [`TabId`], an enum of views, or a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab<I> {
    /// What the app calls it.
    pub id: I,
    /// What the strip shows.
    pub label: String,
    /// A permanent tab cannot be closed.
    pub is_permanent: bool,
}

impl<I> Tab<I> {
    /// A tab that can be closed.
    pub fn new(id: I, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            is_permanent: false,
        }
    }

    /// A tab that cannot be closed.
    pub fn permanent(id: I, label: impl Into<String>) -> Self {
        Self {
            is_permanent: true,
            ..Self::new(id, label)
        }
    }
}

/// How the strip looks.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabStripSettings {
    /// Whether labels are numbered from 1. Default: yes.
    pub is_numbered: bool,
    /// Between tabs. Default: two spaces.
    pub separator: String,
    /// Before the first tab, muted. Default: none.
    pub prefix: Option<String>,
}

impl Default for TabStripSettings {
    fn default() -> Self {
        Self {
            is_numbered: true,
            separator: "  ".to_owned(),
            prefix: None,
        }
    }
}

impl TabStripSettings {
    /// Whether labels are numbered from 1.
    #[must_use]
    pub const fn with_numbers(mut self, is_numbered: bool) -> Self {
        self.is_numbered = is_numbered;
        self
    }

    /// The text between two tabs, and between the prefix and the first one.
    #[must_use]
    pub fn with_separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = separator.into();
        self
    }

    /// The text before the first tab.
    #[must_use]
    pub fn with_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }
}

/// Tabs in the order they were added, one of them active.
///
/// ```
/// use avandar_tui_widgets::layout::{Tab, TabsState};
///
/// let mut tabs = TabsState::new(Tab::permanent("main", "Main"));
/// tabs.insert(Tab::new("notes", "notes"));
/// // Opening a tab does not select it.
/// assert_eq!(tabs.active_id(), &"main");
/// assert!(tabs.select_number(2));
/// assert_eq!(tabs.active_id(), &"notes");
/// ```
#[derive(Debug, Clone)]
pub struct TabsState<I> {
    /// Never empty, and no id is there twice.
    tabs: Vec<Tab<I>>,
    active_index: usize,
    settings: TabStripSettings,
    /// The first cell of the strip on screen, as the last draw left it.
    first_cell: usize,
}

impl<I: Clone + Eq> TabsState<I> {
    /// The first tab is active. There is always at least one tab.
    #[must_use]
    pub fn new(first_tab: Tab<I>) -> Self {
        Self {
            tabs: vec![first_tab],
            active_index: 0,
            settings: TabStripSettings::default(),
            first_cell: 0,
        }
    }

    /// The same tabs with another look.
    #[must_use]
    pub fn with_settings(mut self, settings: TabStripSettings) -> Self {
        self.settings = settings;
        self
    }

    /// Every tab, in order.
    #[must_use]
    pub fn tabs(&self) -> &[Tab<I>] {
        &self.tabs
    }

    /// The id of the active tab.
    #[must_use]
    pub fn active_id(&self) -> &I {
        &self.tabs[self.active_index].id
    }

    /// The position of the active tab, from zero.
    #[must_use]
    pub const fn active_index(&self) -> usize {
        self.active_index
    }

    /// Add a tab at the end without selecting it. `false`, and nothing
    /// changes, when the id is already there.
    pub fn insert(&mut self, tab: Tab<I>) -> bool {
        let is_new = self.find_index(&tab.id).is_none();
        if is_new {
            self.tabs.push(tab);
        }
        is_new
    }

    /// Close a tab. The one before it becomes active when it was the active
    /// one, or the one after it when it was the first. `None` for an unknown
    /// id, a permanent tab, or the only tab.
    pub fn close(&mut self, id: &I) -> Option<Tab<I>> {
        let index = self.find_index(id)?;
        if self.tabs[index].is_permanent || self.tabs.len() == 1 {
            return None;
        }
        if index <= self.active_index {
            self.active_index = self.active_index.saturating_sub(1);
        }
        Some(self.tabs.remove(index))
    }

    /// Give a tab another label. `false` for an unknown id.
    pub fn rename(&mut self, id: &I, label: impl Into<String>) -> bool {
        let Some(index) = self.find_index(id) else {
            return false;
        };
        self.tabs[index].label = label.into();
        true
    }

    /// Show another set, for tabs that depend on what is open. The active tab
    /// stays active when its id is still there, otherwise the first one is.
    /// `false`, and nothing changes, when `tabs` is empty or repeats an id.
    pub fn replace_tabs(&mut self, tabs: Vec<Tab<I>>) -> bool {
        let is_repeated = |(index, tab): (usize, &Tab<I>)| {
            tabs[..index].iter().any(|earlier| earlier.id == tab.id)
        };
        if tabs.is_empty() || tabs.iter().enumerate().any(is_repeated) {
            return false;
        }
        let active_id = self.active_id();
        self.active_index = tabs
            .iter()
            .position(|tab| tab.id == *active_id)
            .unwrap_or_default();
        self.tabs = tabs;
        true
    }

    /// Make a tab active. Returns whether the active tab changed.
    pub fn select(&mut self, id: &I) -> bool {
        self.find_index(id)
            .is_some_and(|index| self.select_index(index))
    }

    /// Select the tab with this number, from 1. Returns whether the active tab
    /// changed.
    pub fn select_number(&mut self, number: usize) -> bool {
        number
            .checked_sub(1)
            .is_some_and(|index| self.select_index(index))
    }

    /// Move by this many tabs, wrapping. Returns whether the active tab
    /// changed.
    pub fn cycle(&mut self, steps: i32) -> bool {
        let num_tabs = self.tabs.len();
        let distance = usize::try_from(steps.unsigned_abs()).unwrap_or(usize::MAX) % num_tabs;
        let num_forward_steps = if steps < 0 {
            num_tabs - distance
        } else {
            distance
        };
        self.select_index((self.active_index + num_forward_steps) % num_tabs)
    }

    /// One row, or none when `width` is 0.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        match width {
            WidthLimit::Natural => vec![strip::create_natural_line(
                &self.tabs,
                self.active_index,
                &self.settings,
                theme,
            )],
            WidthLimit::Cells(0) => Vec::new(),
            WidthLimit::Cells(width) => {
                let strip = self.create_strip(theme);
                let width = usize::from(width);
                let first_cell = strip.first_cell_to_show(self.first_cell, width);
                vec![strip.to_line(first_cell, width, theme)]
            }
        }
    }

    /// A widget that draws the strip on the first row of its area.
    ///
    /// It remembers which part of a strip wider than its row was on screen, so
    /// moving between tabs that are both visible does not shift the strip.
    #[must_use]
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |size: Size| {
            if size.width > 0 && size.height > 0 {
                let strip = self.create_strip(theme);
                self.first_cell = strip.first_cell_to_show(self.first_cell, size.width.into());
            }
            self.to_lines(WidthLimit::Cells(size.width), theme)
        })
    }

    fn create_strip(&self, theme: &Theme) -> TabStrip {
        TabStrip::new(&self.tabs, self.active_index, &self.settings, theme)
    }

    fn find_index(&self, id: &I) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == *id)
    }

    const fn select_index(&mut self, index: usize) -> bool {
        let has_changed = index != self.active_index && index < self.tabs.len();
        if has_changed {
            self.active_index = index;
        }
        has_changed
    }
}
