//! A GPUI test app set up as the standalone app sets up its own: settings and key bindings.

use gpui::{Entity, Focusable, Render, TestAppContext, VisualTestContext};
use jetdiff_app::Config;

use crate::{Settings, key_bindings};

/// Opens the view in a window with the focus inside it, so the keys reach it.
pub(crate) fn open<V: Render + Focusable>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut gpui::Context<V>) -> V,
) -> (Entity<V>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(Settings::new(&Config::default(), "test"));
        let bindings = key_bindings(cx);
        cx.bind_keys(bindings);
    });
    let (view, cx) = cx.add_window_view(|_, cx| build(cx));
    cx.update(|window, cx| window.focus(&view.focus_handle(cx), cx));
    cx.run_until_parked();
    (view, cx)
}
