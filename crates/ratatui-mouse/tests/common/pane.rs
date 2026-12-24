//! One borrowed text pane that controller tests use as both the surface set
//! and the surface.

use std::ops::RangeInclusive;

use ratatui_mouse::{
    ContentPoint, ContentRange, LineSurface, MouseEncoding, MouseTracking, PaneMouseRequest,
    ScrollPosition, SelectableSurface, SurfaceSet, WordCharacters,
};

use super::TestTarget;

/// A pane over borrowed rows of text for controller tests.
///
/// It answers only for `target`, can vanish between events through
/// `is_present`, and reports `request` as the mouse modes its program asked
/// for, for example to test forwarding or a pane that closes mid-gesture.
pub struct TextPane<'a> {
    /// The rows under selection.
    pub surface: LineSurface<'a, &'static str>,
    /// The only target this pane answers for.
    pub target: TestTarget,
    /// Whether the pane still exists; false makes every lookup miss.
    pub is_present: bool,
    /// The pane program's mouse request, or none for plain text.
    pub request: Option<PaneMouseRequest>,
}

/// A present pane at `target` over `rows`, four rows high, with no request.
#[must_use]
pub fn create_text_pane<'a>(
    target: TestTarget,
    rows: &'a [&'static str],
    scroll: &'a mut ScrollPosition,
) -> TextPane<'a> {
    TextPane {
        surface: LineSurface::new(rows, scroll, 4),
        target,
        is_present: true,
        request: None,
    }
}

impl SurfaceSet<TestTarget> for TextPane<'_> {
    fn surface_mut(&mut self, target: &TestTarget) -> Option<&mut dyn SelectableSurface> {
        (self.is_present && *target == self.target).then_some(self as &mut dyn SelectableSurface)
    }
}

impl SelectableSurface for TextPane<'_> {
    fn origin(&self) -> ContentPoint {
        self.surface.origin()
    }
    fn line_bounds(&self) -> RangeInclusive<i64> {
        self.surface.line_bounds()
    }
    fn character_at(&mut self, point: ContentPoint) -> ContentRange {
        self.surface.character_at(point)
    }
    fn word_at(
        &mut self,
        point: ContentPoint,
        word_characters: &WordCharacters,
    ) -> Option<ContentRange> {
        self.surface.word_at(point, word_characters)
    }
    fn line_at(&mut self, line: i64) -> ContentRange {
        self.surface.line_at(line)
    }
    fn text(&mut self, range: ContentRange) -> String {
        self.surface.text(range)
    }
    fn scroll_by(&mut self, rows: i32) -> i32 {
        self.surface.scroll_by(rows)
    }
    fn pane_request(&self) -> Option<PaneMouseRequest> {
        self.request
    }
}

/// A pane program's request for `tracking` reports in `encoding`, on the main
/// screen with normal cursor keys.
#[must_use]
pub const fn create_pane_request(
    tracking: MouseTracking,
    encoding: MouseEncoding,
) -> PaneMouseRequest {
    PaneMouseRequest {
        tracking,
        encoding,
        is_alternate_screen: false,
        is_application_cursor: false,
    }
}
