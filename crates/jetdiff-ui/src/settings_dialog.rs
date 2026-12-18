//! Modal settings for both the repository and file pair windows.

mod form;
mod input;

use gpui::{
    AnyView, App, Context, Entity, FocusHandle, KeyDownEvent, Modifiers, Render, Window, actions,
    div, prelude::*, px, rgba,
};
use jetdiff_app::config::ConfigEdit;

use crate::Settings;
use crate::button_group::{self, Button};
use crate::text::SANS;

use form::Form;

actions!(jetdiff, [OpenSettings]);

const WIDTH: f32 = 480.;
const SCRIM: u32 = 0x00000080;

pub struct SettingsHost {
    content: AnyView,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
    dialog: Option<Result<Box<Form>, String>>,
}

impl SettingsHost {
    pub fn new(view: Entity<impl Render>, cx: &App) -> Self {
        Self {
            content: view.into(),
            focus: cx.focus_handle(),
            previous: None,
            dialog: None,
        }
    }

    fn open(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            return;
        }
        self.previous = window.focused(cx);
        self.dialog = Some(ConfigEdit::open().map(Form::new).map(Box::new));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog = None;
        if let Some(previous) = self.previous.take() {
            window.focus(&previous, cx);
        }
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Ok(form)) = &mut self.dialog
            && !form.save()
        {
            cx.notify();
            return;
        }
        self.close(window, cx);
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if self.dialog.is_none() {
            if key.key == "," && key.modifiers == Modifiers::secondary_key(cx) {
                cx.stop_propagation();
                self.open(&OpenSettings, window, cx);
            }
            return;
        }
        cx.stop_propagation();
        match key.key.as_str() {
            "escape" => self.close(window, cx),
            "enter" => self.save(window, cx),
            _ => {
                if let Some(Ok(form)) = &mut self.dialog {
                    form.key_down(key, cx);
                    cx.notify();
                }
            }
        }
    }
}

impl Render for SettingsHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.global::<Settings>().theme.palette;
        let root = div()
            .size_full()
            .relative()
            .on_action(cx.listener(Self::open))
            .capture_key_down(cx.listener(Self::key_down))
            .child(self.content.clone());
        let Some(dialog) = &self.dialog else {
            return root;
        };
        let cancel = Button::new(
            if dialog.is_ok() { "Cancel" } else { "Close" },
            cx.listener(|host, _, window, cx| host.close(window, cx)),
        );
        let mut card = div()
            .id("settings-dialog")
            .w(px(WIDTH))
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded_lg()
            .shadow_lg()
            .border_1()
            .border_color(palette.border)
            .bg(palette.surface)
            .font_family(SANS)
            .text_sm()
            .text_color(palette.primary)
            .child(div().text_xl().text_color(palette.strong).child("Settings"));
        let mut footer = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .gap_2()
            .child(button_group::toggle("cancel", cancel, &palette, 1.));
        match dialog {
            Ok(form) => {
                card = card
                    .child(
                        div()
                            .text_color(palette.muted)
                            .child("Changes take effect the next time you start Jetdiff."),
                    )
                    .child(form.render(&palette, cx));
                let save = Button::new(
                    "Save",
                    cx.listener(|host, _, window, cx| host.save(window, cx)),
                )
                .active(true);
                footer = footer.child(button_group::toggle("save", save, &palette, 1.));
            }
            Err(error) => card = card.child(error.clone()),
        }
        root.child(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .track_focus(&self.focus)
                .bg(rgba(SCRIM))
                .flex()
                .items_center()
                .justify_center()
                .p_3()
                .child(card.child(footer)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use jetdiff_app::Config;

    struct Content(FocusHandle);

    impl Render for Content {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().track_focus(&self.0).size_full()
        }
    }

    #[gpui::test]
    fn shortcut_opens_and_escape_restores_focus(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Settings::new(&Config::default(), "test")));
        let (host, cx) = cx.add_window_view(|window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            let content = cx.new(|_| Content(focus));
            SettingsHost::new(content, cx)
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("secondary-,");
        let previous = host.read_with(cx, |host, _| {
            assert!(host.dialog.is_some());
            host.previous.clone().unwrap()
        });
        cx.update(|window, _| assert!(!previous.is_focused(window)));
        cx.simulate_keystrokes("tab v escape");
        assert!(host.read_with(cx, |host, _| host.dialog.is_none()));
        cx.update(|window, _| assert!(previous.is_focused(window)));
    }
}
