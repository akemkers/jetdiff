//! What the tree and the commit list have in common: sizes, keys and how the selection and the
//! cursor look.

use gpui::{Div, Hsla, KeyDownEvent, div, prelude::*, px};

use crate::theme::UiPalette;

pub const ROW_HEIGHT: f32 = 22.;
pub const TEXT_SIZE: f32 = 15.;
pub const PAD_LEFT: f32 = 8.;
pub const PAD_RIGHT: f32 = 12.;
pub const GAP: f32 = 4.;
/// A repo in a workspace reads as a label over what is in it, like the heading of the section.
pub const REPO_SIZE: f32 = 12.;
const REPO_LINE: f32 = 1.;
/// Of the selection's fill, for the cursor.
const CURSOR_OPACITY: f32 = 0.5;

pub enum ListKey {
    Down,
    Up,
    Select,
}

pub fn list_key(ev: &KeyDownEvent) -> Option<ListKey> {
    if ev.keystroke.modifiers.modified() {
        return None;
    }
    match ev.keystroke.key.as_str() {
        "j" | "down" => Some(ListKey::Down),
        "k" | "up" => Some(ListKey::Up),
        "enter" | "l" => Some(ListKey::Select),
        _ => None,
    }
}

/// The selection is filled. The cursor, shown only with focus, is filled more faintly.
pub fn row_background(
    selected: bool,
    cursor: bool,
    focused: bool,
    palette: &UiPalette,
) -> Option<Hsla> {
    if selected {
        Some(palette.selected)
    } else if cursor && focused {
        // Opaque, since the ring for Local changes is filled with it to cover the line
        Some(
            palette
                .surface
                .blend(palette.selected.opacity(CURSOR_OPACITY)),
        )
    } else {
        None
    }
}

/// The line across the top of a repo's row in a workspace, which is a header in the file tree and
/// in the commit list. The row is `relative` and filled with `file_header`.
pub fn repo_header_line(palette: &UiPalette, scale: f32) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(REPO_LINE * scale))
        .bg(palette.border)
}
