use gpui::TestAppContext;

use super::*;
use crate::temp_repo::TempRepo;
use crate::test_app;

fn open_branch<'a>(
    repo: &TempRepo,
    cx: &'a mut TestAppContext,
) -> (Entity<RepoView>, &'a mut gpui::VisualTestContext) {
    let (repo_source, commits) = RepoSource::open(repo.path()).unwrap();
    test_app::open(cx, |cx| RepoView::new(repo_source, Some(commits), cx))
}

#[gpui::test]
fn opens_a_branch_on_the_first_file(cx: &mut TestAppContext) {
    let repo = TempRepo::feature_branch("first-file");
    let (view, cx) = open_branch(&repo, cx);
    let selected = view.read_with(cx, |view, cx| view.selection.read(cx).0);
    assert_eq!(selected, Some(0));
}

#[gpui::test]
fn zoom_in_scales_the_side_panel(cx: &mut TestAppContext) {
    let repo = TempRepo::feature_branch("zoom-in");
    let (view, cx) = open_branch(&repo, cx);
    cx.simulate_keystrokes("secondary-+");
    assert!(view.read_with(cx, |view, _| view.scale) > 1.);
}

#[gpui::test]
fn b_toggles_the_side_panel(cx: &mut TestAppContext) {
    let repo = TempRepo::feature_branch("side-panel");
    let (view, cx) = open_branch(&repo, cx);
    let open = view.read_with(cx, |view, _| view.side_panel_open);
    cx.simulate_keystrokes("b");
    assert_eq!(view.read_with(cx, |view, _| view.side_panel_open), !open);
}

#[gpui::test]
fn tab_selects_the_next_file(cx: &mut TestAppContext) {
    let repo = TempRepo::feature_branch("next-file");
    let (view, cx) = open_branch(&repo, cx);
    cx.simulate_keystrokes("tab");
    let selected = view.read_with(cx, |view, cx| view.selection.read(cx).0);
    assert_eq!(selected, Some(1));
}

#[gpui::test]
fn v_switches_the_diff_mode(cx: &mut TestAppContext) {
    let repo = TempRepo::feature_branch("diff-mode");
    let (view, cx) = open_branch(&repo, cx);
    cx.simulate_keystrokes("v");
    assert!(view.read_with(cx, |view, cx| view.diff.read(cx).is_unified()));
}
