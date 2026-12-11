//! The rows of the commit list, laid out from the repos' histories and what is selected.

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
    /// Back from one repo to every repo in a workspace.
    AllRepos,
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

/// While every repo is shown, one row per repo with changes, to go into it. In a repo, a row back
/// to every repo, and the repo's Branch with its slices under it. Only own commits, since a
/// workspace is about the branches.
pub(super) fn workspace_rows(histories: &[RepoHistory], selected: &Selected) -> Vec<Row> {
    let Some(repo) = selected.repo() else {
        return histories
            .iter()
            .filter(|history| history.has_changes != Some(false))
            .map(|history| branch_row(history, workspace_label(history), 0))
            .collect();
    };
    let mut rows = vec![Row {
        kind: RowKind::AllRepos,
        selected: Selected::branch(),
        indent: 0,
    }];
    if let Some(history) = histories
        .iter()
        .find(|history| history.name.as_deref() == Some(repo))
    {
        rows.push(branch_row(history, workspace_label(history), 0));
        rows.extend(slice_rows(history, 1));
    }
    rows
}

pub(super) fn branch_label(history: &RepoHistory) -> String {
    history.branch_name.as_deref().unwrap_or(BRANCH).to_owned()
}

fn workspace_label(history: &RepoHistory) -> String {
    let name = history.name.as_deref().unwrap_or_default();
    format!("{name} · {}", branch_label(history))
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
