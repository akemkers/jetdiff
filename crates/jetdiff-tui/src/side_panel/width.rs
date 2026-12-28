//! The width of the side panel. It fits the content until it is dragged at the right edge with the mouse.

use std::time::Instant;

use jetdiff_app::{count_label, file_name};
use jetdiff_files::RowKind;
use jetdiff_viewmodel::columns::display_width;

use super::{BORDER, INDENT, LEFT_MARGIN, MARKER, REPO_MARK, SidePanel};
use crate::edge_grab::{EdgeGrab, grab_offset};

/// Width in columns.
const MIN_WIDTH: u16 = 24;
/// The automatic width never takes more than this of the window, as in GPUI.
const MAX_AUTO_FRACTION: f32 = 0.4;
/// A dragged width never takes more than this of the window, as in GPUI.
const MAX_FRACTION: f32 = 0.8;

#[derive(Default)]
pub(super) struct SidePanelWidth {
    /// Set with the mouse. `None` fits the content.
    manual: Option<u16>,
    grab: EdgeGrab,
}

impl SidePanelWidth {
    fn resolve(&self, content: u16, window: u16) -> u16 {
        let (width, max_fraction) = match self.manual {
            Some(width) => (width, MAX_FRACTION),
            None => (content, MAX_AUTO_FRACTION),
        };
        let max = (window as f32 * max_fraction) as u16;
        width.clamp(MIN_WIDTH, max.max(MIN_WIDTH))
    }
}

impl SidePanel {
    pub fn width(&self, window_width: u16) -> u16 {
        self.width.resolve(self.content_width(), window_width)
    }

    /// A press on the right edge or beside it grabs it, and a double click fits the content again.
    /// `false` when the press is somewhere else.
    pub fn grab_edge(&mut self, x: u16, now: Instant) -> bool {
        let Some(offset) = grab_offset(self.edge(), x) else {
            self.press_elsewhere();
            return false;
        };
        if self.width.grab.press(now, offset) {
            self.width.manual = None;
        }
        true
    }

    pub fn is_dragging_edge(&self) -> bool {
        self.width.grab.is_dragging()
    }

    /// The mouse is in column `x` while the edge is dragged.
    pub fn drag_edge(&mut self, x: u16) {
        let edge = self.width.grab.drag_to(x);
        self.width.manual = Some(edge.saturating_sub(self.area.x) + 1);
    }

    pub fn release_edge(&mut self) {
        self.width.grab.release();
    }

    pub fn press_elsewhere(&mut self) {
        self.width.grab.press_elsewhere();
    }

    /// The column of the right edge.
    fn edge(&self) -> u16 {
        self.area.right().saturating_sub(1)
    }

    fn content_width(&self) -> u16 {
        let changed_files = self.files.changed_files();
        let icon_width = if self.icons { 2 } else { 0 };
        self.files
            .rows()
            .iter()
            .map(|row| {
                let text = match &row.kind {
                    RowKind::Dir {
                        name, count, repo, ..
                    } => {
                        let mark = if *repo && !self.icons {
                            display_width(REPO_MARK)
                        } else {
                            0
                        };
                        mark + display_width(name) + 1 + count_label(*count).len()
                    }
                    &RowKind::File(index) => {
                        let file = &changed_files[index];
                        let renamed = file
                            .renamed_from_label()
                            .map_or(0, |label| 1 + display_width(&label));
                        display_width(file_name(&file.path)) + renamed
                    }
                };
                LEFT_MARGIN + INDENT * row.depth + MARKER + icon_width + text + BORDER
            })
            .max()
            .unwrap_or(0) as u16
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use jetdiff_app::Files;
    use jetdiff_viewmodel::Theme;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    use super::*;

    const WINDOW: Rect = Rect::new(0, 0, 100, 10);

    fn render(side_panel: &mut SidePanel) -> u16 {
        let width = side_panel.width(WINDOW.width);
        let area = Rect { width, ..WINDOW };
        let mut buf = Buffer::empty(WINDOW);
        side_panel.render(area, None, None, &Theme::built_in(), &mut buf);
        width
    }

    #[test]
    fn the_edge_is_dragged_within_the_limits() {
        let mut side_panel = SidePanel::new(Files::new(Vec::new().into()), None, false);
        assert_eq!(render(&mut side_panel), MIN_WIDTH);
        let now = Instant::now();
        assert!(!side_panel.grab_edge(10, now));
        // Grabbed one column left of the edge, which keeps its distance to the mouse
        assert!(side_panel.grab_edge(MIN_WIDTH - 2, now));
        for (x, width) in [(48, 50), (99, 80), (0, MIN_WIDTH), (58, 60)] {
            side_panel.drag_edge(x);
            assert_eq!(render(&mut side_panel), width);
        }
        side_panel.release_edge();
        assert!(!side_panel.is_dragging_edge());
        assert_eq!(render(&mut side_panel), 60);
    }

    #[test]
    fn a_double_click_on_the_edge_fits_the_content_again() {
        let mut side_panel = SidePanel::new(Files::new(Vec::new().into()), None, false);
        render(&mut side_panel);
        let now = Instant::now();
        side_panel.grab_edge(MIN_WIDTH - 1, now);
        side_panel.drag_edge(59);
        side_panel.release_edge();
        assert_eq!(render(&mut side_panel), 60);
        side_panel.grab_edge(59, now);
        side_panel.release_edge();
        side_panel.grab_edge(59, now + Duration::from_millis(100));
        assert_eq!(render(&mut side_panel), MIN_WIDTH);
    }
}
