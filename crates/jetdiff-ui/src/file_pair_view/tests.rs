use gpui::TestAppContext;

use super::*;
use crate::temp_repo::TempRepo;
use crate::test_app;

#[gpui::test]
fn v_switches_the_diff_mode(cx: &mut TestAppContext) {
    let folder = TempRepo::new("file-pair");
    folder.write("left.rs", "fn a() {}\n");
    folder.write("right.rs", "fn a() {\n    1;\n}\n");
    let path = |name: &str| folder.path().join(name).display().to_string();
    let file_pair = FilePair::new(path("left.rs"), path("right.rs"));
    let diff = file_pair.read().unwrap();
    let (view, cx) = test_app::open(cx, |cx| FilePairView::new(file_pair, diff, cx));
    cx.simulate_keystrokes("v");
    assert!(view.read_with(cx, |view, cx| view.diff.read(cx).is_unified()));
}
