//! Single-line editing for the walkthrough fields.

use gpui::{App, Keystroke};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Field {
    Model,
    Language,
    Command,
}

pub(super) struct Cursor {
    field: Field,
    offset: usize,
    selected: bool,
}

impl Cursor {
    pub(super) fn new(field: Field, text: &str) -> Self {
        Self {
            field,
            offset: text.len(),
            selected: true,
        }
    }

    pub(super) fn field(&self) -> Field {
        self.field
    }

    pub(super) fn display(&self, text: &str) -> String {
        if self.selected {
            return text.to_owned();
        }
        let mut display = text.to_owned();
        display.insert(self.offset, '│');
        display
    }

    pub(super) fn selected(&self) -> bool {
        self.selected
    }

    pub(super) fn edit(&mut self, text: &mut String, key: &Keystroke, cx: &App) {
        let previous = text[..self.offset]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index);
        let next = self.offset + text[self.offset..].chars().next().map_or(0, char::len_utf8);
        let secondary = key.modifiers.secondary(cx);
        match key.key.as_str() {
            "a" if secondary => {
                self.selected = true;
                return;
            }
            "left" => {
                self.offset = if self.selected || secondary {
                    0
                } else {
                    previous
                }
            }
            "right" => {
                self.offset = if self.selected || secondary {
                    text.len()
                } else {
                    next
                }
            }
            "home" => self.offset = 0,
            "end" => self.offset = text.len(),
            name => {
                let insert = match name {
                    "backspace" | "delete" => String::new(),
                    "v" if secondary => {
                        let Some(value) = cx.read_from_clipboard().and_then(|item| item.text())
                        else {
                            return;
                        };
                        value.replace(['\r', '\n'], "")
                    }
                    _ if key.modifiers.platform || key.modifiers.control => return,
                    "space" => " ".into(),
                    _ => {
                        let Some(value) = &key.key_char else { return };
                        value.clone()
                    }
                };
                let range = if self.selected {
                    0..text.len()
                } else {
                    match name {
                        "backspace" => previous..self.offset,
                        "delete" => self.offset..next,
                        _ => self.offset..self.offset,
                    }
                };
                self.offset = range.start + insert.len();
                text.replace_range(range, &insert);
            }
        }
        self.selected = false;
    }
}
