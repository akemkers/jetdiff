//! Draft values and controls for the settings dialog.

use gpui::{App, Context, Div, Keystroke, div, prelude::*, px};
use jetdiff_app::{Config, config::ConfigEdit};
use jetdiff_viewmodel::ThemeName;
use jetdiff_viewmodel::metrics::{MAX_FONT_SIZE, MIN_FONT_SIZE};

use super::{
    SettingsHost,
    input::{Cursor, Field},
};
use crate::button_group::{self, Button};
use crate::theme::UiPalette;

const FIELD_WIDTH: f32 = 290.;

pub(super) struct Form {
    edit: ConfigEdit,
    draft: Config,
    command: String,
    cursor: Option<Cursor>,
    error: Option<String>,
}

impl Form {
    pub(super) fn new(edit: ConfigEdit) -> Self {
        Self {
            draft: edit.initial().clone(),
            command: edit.command_text(),
            edit,
            cursor: None,
            error: None,
        }
    }

    pub(super) fn save(&mut self) -> bool {
        self.error = self.commit().err();
        self.error.is_none()
    }

    fn commit(&mut self) -> Result<(), String> {
        if self.draft.walkthrough.language.trim().is_empty()
            || self.draft.walkthrough.model.trim().is_empty()
        {
            return Err("Enter a walkthrough model and language.".into());
        }
        self.draft.walkthrough.command = ConfigEdit::parse_command(&self.command)?;
        self.edit.save(&self.draft)
    }

    fn text(&self, field: Field) -> &str {
        match field {
            Field::Command => &self.command,
            Field::Model => &self.draft.walkthrough.model,
            Field::Language => &self.draft.walkthrough.language,
        }
    }

    fn select(&mut self, field: Field) {
        self.cursor = Some(Cursor::new(field, self.text(field)));
    }

    pub(super) fn key_down(&mut self, key: &Keystroke, cx: &App) {
        if key.key == "tab" {
            let field = match (self.cursor.as_ref().map(Cursor::field), key.modifiers.shift) {
                (Some(Field::Model), false) | (Some(Field::Command), true) => Field::Language,
                (Some(Field::Language), false) | (Some(Field::Model) | None, true) => {
                    Field::Command
                }
                _ => Field::Model,
            };
            self.select(field);
        } else if let Some(cursor) = &mut self.cursor {
            let text = match cursor.field() {
                Field::Command => &mut self.command,
                Field::Model => &mut self.draft.walkthrough.model,
                Field::Language => &mut self.draft.walkthrough.language,
            };
            cursor.edit(text, key, cx);
        }
    }

    pub(super) fn render(&self, palette: &UiPalette, cx: &Context<SettingsHost>) -> Div {
        let size = self.draft.font_size;
        let smaller = button("−", cx, |config| {
            config.font_size = (config.font_size - 1.).max(MIN_FONT_SIZE)
        })
        .enabled(size > MIN_FONT_SIZE);
        let larger = button("+", cx, |config| {
            config.font_size = (config.font_size + 1.).min(MAX_FONT_SIZE)
        })
        .enabled(size < MAX_FONT_SIZE);
        let font = div()
            .flex()
            .gap_3()
            .items_center()
            .child(button_group::toggle("smaller", smaller, palette, 1.))
            .child(size.to_string())
            .child(button_group::toggle("larger", larger, palette, 1.));
        let choice = |label, active, options: [&'static str; 2], set: fn(&mut Config, bool)| {
            let buttons = options
                .into_iter()
                .zip([false, true])
                .map(|(name, value)| {
                    button(name, cx, move |config| set(config, value)).active(active == value)
                })
                .collect();
            row(label, button_group::group(label, buttons, palette, 1.))
        };
        let toggle = |label, active, set| choice(label, active, ["Off", "On"], set);
        let section = |name: &'static str| {
            div()
                .mt_2()
                .pt_2()
                .border_t_1()
                .border_color(palette.border)
                .text_color(palette.muted)
                .child(name)
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .child(choice(
                "Theme",
                self.draft.theme == ThemeName::Christmas,
                ThemeName::ALL.map(ThemeName::label),
                |config, christmas| {
                    config.theme = if christmas {
                        ThemeName::Christmas
                    } else {
                        ThemeName::Default
                    }
                },
            ))
            .child(row("Font size", font))
            .child(choice(
                "Diff mode",
                self.draft.unified,
                ["Split", "Unified"],
                |config, value| config.unified = value,
            ))
            .child(toggle(
                "Fold unchanged lines",
                self.draft.fold_unchanged,
                |config, value| config.fold_unchanged = value,
            ))
            .child(toggle(
                "Show side panel",
                self.draft.side_panel.open,
                |config, value| config.side_panel.open = value,
            ))
            .child(section("Walkthrough"))
            .child(self.input("Model", Field::Model, palette, cx))
            .child(self.input("Language", Field::Language, palette, cx))
            .child(self.input("Command", Field::Command, palette, cx))
            .child(section("Terminal"))
            .child(toggle(
                "File icons",
                self.draft.terminal.icons,
                |config, value| config.terminal.icons = value,
            ))
            .child(toggle(
                "Smooth scroll",
                self.draft.terminal.smooth_scroll,
                |config, value| config.terminal.smooth_scroll = value,
            ))
            .children(
                self.error
                    .clone()
                    .map(|message| div().text_color(palette.accent).child(message)),
            )
    }

    fn input(
        &self,
        label: &'static str,
        field: Field,
        palette: &UiPalette,
        cx: &Context<SettingsHost>,
    ) -> Div {
        let cursor = self
            .cursor
            .as_ref()
            .filter(|cursor| cursor.field() == field);
        let text = self.text(field);
        let value = cursor.map_or_else(|| text.to_owned(), |cursor| cursor.display(text));
        row(
            label,
            div()
                .id(label)
                .w(px(FIELD_WIDTH))
                .px_2()
                .py_1()
                .rounded_md()
                .border_1()
                .border_color(if cursor.is_some() {
                    palette.accent
                } else {
                    palette.border
                })
                .bg(if cursor.is_some_and(Cursor::selected) {
                    palette.selected
                } else {
                    palette.page
                })
                .cursor_text()
                .child(value)
                .on_click(cx.listener(move |host, _, _, cx| {
                    if let Some(Ok(form)) = &mut host.dialog {
                        form.select(field);
                        cx.notify();
                    }
                })),
        )
    }
}

fn button(
    label: &'static str,
    cx: &Context<SettingsHost>,
    change: impl Fn(&mut Config) + 'static,
) -> Button {
    Button::new(
        label,
        cx.listener(move |host, _, _, cx| {
            if let Some(Ok(form)) = &mut host.dialog {
                form.cursor = None;
                change(&mut form.draft);
                cx.notify();
            }
        }),
    )
}

fn row(label: &'static str, control: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(label)
        .child(control)
}
