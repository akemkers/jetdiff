//! The buttons at the right of the diff header: the diff mode and Fold. A button that can't do anything
//! is dimmed, not hidden, as in GPUI.

use jetdiff_viewmodel::Theme;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::color::{color, faded, over};

const SPLIT: &str = " Split ";
const UNIFIED: &str = " Unified ";
const FOLD: &str = " Fold ";
const GAP: u16 = 1;
const RIGHT_MARGIN: u16 = 1;
const DIMMED_OPACITY: f32 = 0.4;

pub const WIDTH: u16 = (SPLIT.len() + UNIFIED.len() + FOLD.len()) as u16 + GAP + RIGHT_MARGIN;

/// What a click on a button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileControl {
    ToggleDiffMode,
    ToggleFolds,
}

#[derive(Debug, Clone, Copy)]
pub struct FileControls {
    pub unified: bool,
    pub can_split: bool,
    pub fold_unchanged: bool,
}

struct Button {
    label: &'static str,
    /// From the left of the file controls.
    column: u16,
    active: bool,
    enabled: bool,
    /// `None` when a click does nothing.
    on_click: Option<FileControl>,
}

impl FileControls {
    pub fn paint(&self, area: Rect, theme: &Theme, buf: &mut Buffer) {
        let palette = &theme.palette;
        let background = color(theme.editor_bg);
        for button in self.buttons() {
            let style = match (button.active, button.enabled) {
                (true, _) => Style::default()
                    .fg(color(palette.strong))
                    .bg(color(palette.selected))
                    .add_modifier(Modifier::BOLD),
                (false, true) => Style::default().fg(color(palette.muted)),
                (false, false) => {
                    Style::default().fg(over(faded(palette.muted, DIMMED_OPACITY), background))
                }
            };
            buf.set_string(area.x + button.column, area.y, button.label, style);
        }
    }

    /// `area` is where the file controls were painted.
    pub fn at(&self, area: Rect, x: u16, y: u16) -> Option<FileControl> {
        if !area.contains((x, y).into()) {
            return None;
        }
        let column = x - area.x;
        self.buttons()
            .into_iter()
            .find(|button| {
                (button.column..button.column + button.label.len() as u16).contains(&column)
            })?
            .on_click
    }

    fn buttons(&self) -> [Button; 3] {
        let split = !self.unified;
        let unified_column = SPLIT.len() as u16;
        [
            Button {
                label: SPLIT,
                column: 0,
                active: split,
                enabled: self.can_split,
                on_click: (self.unified && self.can_split).then_some(FileControl::ToggleDiffMode),
            },
            Button {
                label: UNIFIED,
                column: unified_column,
                active: self.unified,
                enabled: true,
                on_click: split.then_some(FileControl::ToggleDiffMode),
            },
            Button {
                label: FOLD,
                column: unified_column + UNIFIED.len() as u16 + GAP,
                active: self.fold_unchanged,
                enabled: true,
                on_click: Some(FileControl::ToggleFolds),
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(10, 0, WIDTH, 1);

    fn clicks(controls: FileControls) -> [Option<FileControl>; 3] {
        [11, 18, 28].map(|x| controls.at(AREA, x, 0))
    }

    #[test]
    fn a_click_picks_the_diff_mode_not_shown() {
        let split = FileControls {
            unified: false,
            can_split: true,
            fold_unchanged: true,
        };
        let toggle = Some(FileControl::ToggleDiffMode);
        let folds = Some(FileControl::ToggleFolds);
        assert_eq!(clicks(split), [None, toggle, folds]);
        let unified = FileControls {
            unified: true,
            ..split
        };
        assert_eq!(clicks(unified), [toggle, None, folds]);
        let added_file = FileControls {
            can_split: false,
            ..unified
        };
        assert_eq!(clicks(added_file), [None, None, folds]);
        assert_eq!(split.at(AREA, 18, 1), None);
        assert_eq!(split.at(AREA, 9, 0), None);
    }
}
