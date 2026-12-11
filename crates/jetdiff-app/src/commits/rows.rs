//! The rows of the commit list, laid out from the repos' histories.

use jetdiff_git::Commit;

use super::RepoHistory;
use super::selected::{Selected, Slice};

/// The Branch row when HEAD is detached.
pub(super) const BRANCH: &str = "Branch";

pub(super) struct Row {
    pub(super) kind: RowKind,
    pub(super) selected: Selected,
    /// In levels.
    pub(super) indent: usize,
}

pub(super) enum RowKind {
    /// The folder name.
    Workspace(String),
    /// The branch name, or `BRANCH`. In a workspace with the repo's name in front.
    Branch(String),
    LocalChanges,
    Commit(Commit),
}

/// In one repo, Branch with its slices one level under it. Without own commits only the slices.
pub(super) fn repo_rows(history: &RepoHistory) -> Vec<Row> {
    let has_branch_row = history.history.own;
    let mut rows = Vec::new();
    if has_branch_row {
        rows.push(branch_row(history, branch_label(history), 0));
    }
    rows.extend(slice_rows(history, usize::from(has_branch_row)));
    rows
}

/// The workspace at the top. Under it each repo's Branch at the same level, so each repo reads as in
/// a repo of its own, with its slices one level in. Only own commits, since the newest commits of
/// every repo would bury the rest.
pub(super) fn workspace_rows(workspace: &str, histories: &[RepoHistory]) -> Vec<Row> {
    let mut rows = vec![Row {
        kind: RowKind::Workspace(workspace.to_owned()),
        selected: Selected::branch(),
        indent: 0,
    }];
    for history in histories {
        let name = history.name.as_deref().unwrap_or_default();
        let label = format!("{name} · {}", branch_label(history));
        rows.push(branch_row(history, label, 0));
        rows.extend(slice_rows(history, 1));
    }
    rows
}

pub(super) fn branch_label(history: &RepoHistory) -> String {
    history.branch_name.as_deref().unwrap_or(BRANCH).to_owned()
}

fn branch_row(history: &RepoHistory, label: String, indent: usize) -> Row {
    Row {
        kind: RowKind::Branch(label),
        selected: in_repo(history, Slice::Branch),
        indent,
    }
}

fn slice_rows(history: &RepoHistory, indent: usize) -> impl Iterator<Item = Row> + '_ {
    let local_changes = Row {
        kind: RowKind::LocalChanges,
        selected: in_repo(history, Slice::LocalChanges),
        indent,
    };
    let in_workspace = history.name.is_some();
    let commits = history
        .history
        .commits
        .iter()
        .filter(move |_| history.history.own || !in_workspace)
        .map(move |commit| Row {
            kind: RowKind::Commit(commit.clone()),
            selected: in_repo(history, Slice::Commit(commit.hash.clone())),
            indent,
        });
    std::iter::once(local_changes).chain(commits)
}

fn in_repo(history: &RepoHistory, slice: Slice) -> Selected {
    Selected::new(history.name.clone(), slice)
}
