//! The row above the diff: the path and the counts of added and deleted lines at the left, the file
//! controls at the right.

mod file_controls;

use jetdiff_viewmodel::columns::display_width;
use jetdiff_viewmodel::theme::Pill;
use jetdiff_viewmodel::{FileDiff, Side, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Widget};

use crate::color::color;
pub use file_controls::{FileControl, FileControls};

const ELLIPSIS: &str = "…";
/// At least this many columns between the counts and the file controls.
const CONTROLS_GAP: u16 = 1;

/// Gives where the file controls are, `None` when there is only room for the file name and the counts.
pub fn paint(
    path: &str,
    diff: &FileDiff,
    controls: FileControls,
    area: Rect,
    theme: &Theme,
    buf: &mut Buffer,
) -> Option<Rect> {
    let palette = &theme.palette;
    let pills = [
        Span::raw(" "),
        pill(
            '+',
            diff.changed_line_count(Side::Right),
            palette.added_pill,
        ),
        Span::raw(" "),
        pill(
            '−',
            diff.changed_line_count(Side::Left),
            palette.deleted_pill,
        ),
    ];
    let pills_width: usize = pills.iter().map(Span::width).sum();
    let (folder, name) = path.split_at(path.rfind('/').map_or(0, |slash| slash + 1));
    let needed = 1 + display_width(name) + pills_width;
    let controls_width = file_controls::WIDTH + CONTROLS_GAP;
    let controls_area = (needed + controls_width as usize <= area.width as usize).then(|| Rect {
        x: area.right() - file_controls::WIDTH,
        width: file_controls::WIDTH,
        ..area
    });
    let left_width = match controls_area {
        Some(_) => area.width - controls_width,
        None => area.width,
    };
    let folder_width = (left_width as usize).saturating_sub(needed);
    let mut spans = vec![
        Span::raw(" "),
        Span::styled(
            truncated(folder, folder_width),
            Style::default().fg(color(palette.muted)),
        ),
        Span::styled(
            name,
            Style::default()
                .fg(color(palette.strong))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    spans.extend(pills);
    Clear.render(area, buf);
    buf.set_style(area, Style::default().bg(color(theme.editor_bg)));
    buf.set_line(area.x, area.y, &Line::from(spans), left_width);
    if let Some(controls_area) = controls_area {
        controls.paint(controls_area, theme, buf);
    }
    controls_area
}

fn pill(sign: char, count: usize, colors: Pill) -> Span<'static> {
    Span::styled(
        format!(" {sign}{count} "),
        Style::default()
            .fg(color(colors.text))
            .bg(color(colors.background)),
    )
}

/// The start of `folder` with an ellipsis when it is wider than `width`, so the file name always shows.
fn truncated(folder: &str, width: usize) -> String {
    if display_width(folder) <= width {
        return folder.to_owned();
    }
    let Some(room) = width.checked_sub(display_width(ELLIPSIS)) else {
        return String::new();
    };
    let end = folder
        .char_indices()
        .map(|(start, ch)| start + ch.len_utf8())
        .take_while(|&end| display_width(&folder[..end]) <= room)
        .last()
        .unwrap_or(0);
    format!("{}{ELLIPSIS}", &folder[..end])
}

#[cfg(test)]
mod tests {
    use jetdiff_viewmodel::ComparisonPolicy;

    use super::*;

    fn painted(path: &str, width: u16) -> String {
        let diff = FileDiff::new("a\nb\n", "a\nc\nd\n", ComparisonPolicy::Default).unwrap();
        let area = Rect::new(0, 0, width, 1);
        let mut buf = Buffer::empty(area);
        let controls = FileControls {
            unified: false,
            can_split: true,
            fold_unchanged: true,
        };
        paint(path, &diff, controls, area, &Theme::built_in(), &mut buf);
        let text: String = buf.content().iter().map(|cell| cell.symbol()).collect();
        text.trim_end().to_owned()
    }

    #[test]
    fn shows_the_path_and_the_counts() {
        assert_eq!(
            painted("src/app/main.rs", 60),
            " src/app/main.rs  +2   −1            Split  Unified   Fold"
        );
        assert_eq!(painted("main.rs", 30), " main.rs  +2   −1");
    }

    #[test]
    fn the_folder_gives_way_to_the_name_when_space_is_tight() {
        assert_eq!(
            painted("src/app/main.rs", 47),
            " src…main.rs  +2   −1   Split  Unified   Fold"
        );
        assert_eq!(painted("src/app/main.rs", 22), " src…main.rs  +2   −1");
        assert_eq!(painted("src/app/main.rs", 18), " main.rs  +2   −1");
    }
}
