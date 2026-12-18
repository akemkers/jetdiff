use gpui::{Context, Div, div, prelude::*, px};

use super::{NotificationSlotView, release};
use crate::settings::Settings;
use crate::text::SANS;

pub(super) enum Update {
    Available(String),
    Installing,
    Failed(String),
    Installed(String),
}

impl NotificationSlotView {
    pub(super) fn check_for_update(cx: &mut Context<Self>) {
        let current = cx.global::<Settings>().version;
        cx.spawn(async move |this, cx| {
            let check = cx
                .background_executor()
                .spawn(async move { release::check(current) });
            if let Some(version) = check.await {
                this.update(cx, |view, cx| {
                    view.update = Some(Update::Available(version));
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn install(&mut self, version: String, cx: &mut Context<Self>) {
        self.update = Some(Update::Installing);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    match release::install(&version) {
                        Some(()) => Update::Installed(version),
                        None => Update::Failed(version),
                    }
                })
                .await;
            this.update(cx, |view, cx| {
                view.update = Some(result);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn update_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let update = self.update.as_ref()?;
        let palette = cx.global::<Settings>().theme.palette;
        let s = |size: f32| px(size * self.scale);
        let message = match update {
            Update::Available(version) => format!("jetdiff {version} is available"),
            Update::Failed(version) => format!("Couldn't update to {version}"),
            Update::Installing => "Updating jetdiff…".to_owned(),
            Update::Installed(version) => format!("Updated to {version}. Restart to apply."),
        };
        let mut row = div()
            .flex()
            .items_center()
            .gap(s(12.))
            .pl(s(14.))
            .pr(s(8.))
            .py(s(8.))
            .rounded(s(8.))
            .shadow_lg()
            .bg(palette.surface)
            .border_1()
            .border_color(palette.key_label_border)
            .font_family(SANS)
            .text_size(s(13.))
            .text_color(palette.primary)
            .child(div().size(s(7.)).rounded_full().bg(palette.button))
            .child(message);

        if let Update::Available(version) | Update::Failed(version) = update {
            let url = format!("{}/tag/v{version}", release::RELEASES);
            let target = version.clone();
            let label = if matches!(update, Update::Failed(_)) {
                "Retry"
            } else {
                "Update"
            };
            row = row
                .child(
                    div()
                        .id("release-notes")
                        .cursor_pointer()
                        .text_color(palette.accent)
                        .hover(|style| style.underline())
                        .on_click(move |_, _, cx| cx.open_url(&url))
                        .child("What's new"),
                )
                .child(
                    div()
                        .id("install-update")
                        .cursor_pointer()
                        .rounded(s(5.))
                        .px(s(11.))
                        .py(s(4.))
                        .bg(palette.button)
                        .text_color(palette.button_text)
                        .hover(move |style| style.bg(palette.accent))
                        .on_click(
                            cx.listener(move |view, _, _, cx| view.install(target.clone(), cx)),
                        )
                        .child(label),
                );
        }
        if !matches!(update, Update::Installing) {
            row = row.child(
                div()
                    .id("dismiss-update")
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(s(24.))
                    .rounded(s(4.))
                    .text_size(s(17.))
                    .text_color(palette.muted)
                    .hover(move |style| style.bg(palette.selected).text_color(palette.primary))
                    .on_click(cx.listener(|view, _, _, cx| {
                        if !matches!(view.update, Some(Update::Installed(_))) {
                            release::dismiss();
                        }
                        view.update = None;
                        cx.notify();
                    }))
                    .child("×"),
            );
        }
        Some(div().flex().justify_end().pr(s(20.)).pb(s(12.)).child(row))
    }
}
