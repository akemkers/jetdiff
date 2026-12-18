//! The commit list: Branch at the top, with Local changes and the branch's own commits under it as its
//! slices. Without own commits Branch is the same as Local changes, so its row is hidden. On the base
//! branch the newest commits on HEAD follow Local changes instead. In a workspace All repos is at
//! the top, then one row per repo with changes, each with its slices under it until it is closed. The cursor and the selection are kept as what the row shows, not as a row, so they
//! survive a read.

mod rows;
mod selected;

use std::collections::HashSet;

use jetdiff_git::{Commit, History};

use crate::step;
use rows::{Row, RowKind};
pub use selected::Selected;
pub(crate) use selected::Slice;

pub const LOCAL_CHANGES: &str = "Local changes";
/// Enough of a hash to tell commits apart, as git shows it.
const SHORT_HASH: usize = 7;

/// A repo's branch and the commits the commit list shows for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoHistory {
    /// The repo's folder name in a workspace. `None` for the only repo.
    pub(crate) name: Option<String>,
    pub(crate) branch_name: Option<String>,
    pub(crate) history: History,
    /// In a workspace, whether the repo's Branch has changed files. `None` when it wasn't read, so
    /// the last known answer stays.
    pub(crate) has_changes: Option<bool>,
}

impl RepoHistory {
    pub(crate) fn new(name: Option<String>, branch_name: Option<String>, history: History) -> Self {
        Self {
            name,
            branch_name,
            history,
            has_changes: None,
        }
    }
}

pub const ALL_REPOS: &str = "All repos";

pub enum CommitRow<'a> {
    /// Branch in every repo of a workspace.
    AllRepos,
    /// The branch name, or `Branch` when HEAD is detached. In a workspace with the repo's name in front.
    Branch(&'a str),
    LocalChanges,
    Commit(&'a Commit),
}

pub struct Commits {
    /// The folder name, in a workspace.
    workspace: Option<String>,
    histories: Vec<RepoHistory>,
    /// The repos in a workspace whose slices are hidden.
    closed_repos: HashSet<String>,
    rows: Vec<Row>,
    selected: Selected,
    cursor: Selected,
}

impl Commits {
    /// Branch is selected, or Local changes when it is hidden.
    pub fn new(branch_name: Option<String>, history: History) -> Self {
        Self::with_histories(None, vec![RepoHistory::new(None, branch_name, history)])
    }

    /// The workspace is selected: Branch in every repo.
    pub(crate) fn workspace(workspace: String, histories: Vec<RepoHistory>) -> Self {
        Self::with_histories(Some(workspace), histories)
    }

    fn with_histories(workspace: Option<String>, histories: Vec<RepoHistory>) -> Self {
        let selected = Selected::branch().within(&histories);
        let mut commits = Self {
            workspace,
            histories: Vec::new(),
            closed_repos: HashSet::new(),
            rows: Vec::new(),
            cursor: selected.clone(),
            selected,
        };
        commits.set_histories(histories);
        commits
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn is_workspace(&self) -> bool {
        self.workspace.is_some()
    }

    /// The branch, or the workspace's folder name.
    pub fn branch_label(&self) -> String {
        match (&self.workspace, self.histories.first()) {
            (Some(workspace), _) => workspace.clone(),
            (None, Some(history)) => rows::branch_label(history),
            (None, None) => rows::BRANCH.to_owned(),
        }
    }

    pub fn row(&self, row: usize) -> CommitRow<'_> {
        match &self.rows[row].kind {
            RowKind::AllRepos => CommitRow::AllRepos,
            RowKind::Branch(label) => CommitRow::Branch(label),
            RowKind::LocalChanges => CommitRow::LocalChanges,
            RowKind::Commit(commit) => CommitRow::Commit(commit),
        }
    }

    /// Whether a repo's slices are shown. `None` for a row that is not a repo in a workspace.
    pub fn repo_open(&self, row: usize) -> Option<bool> {
        let row = self.rows.get(row)?;
        let repo = row.selected.repo()?;
        matches!(row.kind, RowKind::Branch(_)).then(|| !self.closed_repos.contains(repo))
    }

    /// Shows or hides the slices of the repo on the row.
    pub fn toggle_repo(&mut self, row: usize) {
        let Some(open) = self.repo_open(row) else {
            return;
        };
        let Some(repo) = self.rows[row].selected.repo().map(str::to_owned) else {
            return;
        };
        if open {
            self.closed_repos.insert(repo);
        } else {
            self.closed_repos.remove(&repo);
        }
        self.lay_out();
    }

    /// In levels. The slices sit one level under Branch.
    pub fn indent(&self, row: usize) -> usize {
        self.rows[row].indent
    }

    /// Whether the line through the slices goes on to the next row, which is a slice of the same Branch.
    pub fn line_below(&self, row: usize) -> bool {
        self.rows
            .get(row + 1)
            .is_some_and(|next| matches!(next.kind, RowKind::LocalChanges | RowKind::Commit(_)))
    }

    pub fn is_cursor(&self, row: usize) -> bool {
        self.cursor_row() == row
    }

    pub fn is_selected(&self, row: usize) -> bool {
        self.row_of(&self.selected) == Some(row)
    }

    /// What is selected, in words, for the model that writes a walkthrough.
    pub fn describe_selected(&self) -> String {
        let Some(repo) = self.selected.repo() else {
            return match &self.workspace {
                Some(workspace) => format!(
                    "Branch in each repo in the workspace {workspace}, committed and not, against \
                     where it branched off its base branch. Each repo is a header over its files"
                ),
                None => self.describe_slice(self.histories.first()),
            };
        };
        let history = self
            .histories
            .iter()
            .find(|history| history.name.as_deref() == Some(repo));
        format!("In the repo {repo}: {}", self.describe_slice(history))
    }

    fn describe_slice(&self, history: Option<&RepoHistory>) -> String {
        match self.selected.slice() {
            Slice::Branch => format!(
                "Branch {}, committed and not, against where it branched off its base branch",
                history.map_or(rows::BRANCH.to_owned(), rows::branch_label)
            ),
            Slice::LocalChanges => "Local changes, everything not committed, against HEAD".into(),
            Slice::Commit(hash) => {
                let commit = history
                    .into_iter()
                    .flat_map(|history| &history.history.commits)
                    .find(|commit| &commit.hash == hash);
                let subject = commit.map_or("", |commit| commit.subject.as_str());
                format!("Commit {}: {subject}", &hash[..hash.len().min(SHORT_HASH)])
            }
        }
    }

    /// After a read. `selected` is what the repo source shows now.
    pub fn set_commits(&mut self, histories: Vec<RepoHistory>, selected: Selected) {
        self.selected = selected;
        self.set_histories(histories);
        self.cursor = self.cursor.clone().within(&self.histories);
    }

    fn set_histories(&mut self, mut histories: Vec<RepoHistory>) {
        for history in &mut histories {
            if history.has_changes.is_none() {
                history.has_changes = self
                    .histories
                    .iter()
                    .find(|known| known.name == history.name)
                    .and_then(|known| known.has_changes);
            }
        }
        self.histories = histories;
        self.lay_out();
    }

    fn lay_out(&mut self) {
        self.rows = match &self.workspace {
            Some(_) => rows::workspace_rows(&self.histories, &self.selected, &self.closed_repos),
            None => self.histories.iter().flat_map(rows::repo_rows).collect(),
        };
    }

    /// For when the view could not switch.
    pub fn set_selected(&mut self, selected: Selected) {
        self.selected = selected;
        self.lay_out();
    }

    /// Nothing moves while the list is empty, as in a workspace where no repo has changes.
    pub fn move_cursor(&mut self, down: bool) -> usize {
        let row = match self.row_of(&self.cursor) {
            Some(row) => step(row, down, self.len()),
            None => 0,
        };
        if let Some(selected) = self.selected_at(row) {
            self.cursor = selected;
        }
        row
    }

    /// A click or Enter on the row. A repo that already shows as selected is closed or opened
    /// instead, also when it stands for a slice it hides.
    pub fn activate(&mut self, row: usize) -> Option<Selected> {
        if self.selected_row() == Some(row) && self.repo_open(row).is_some() {
            self.cursor = self.selected_at(row)?;
            self.toggle_repo(row);
            return None;
        }
        self.select(row)
    }

    /// `Some` when the selection changed. `None` for a row past the end.
    pub fn select(&mut self, row: usize) -> Option<Selected> {
        let selected = self.selected_at(row)?;
        self.cursor = selected.clone();
        if selected == self.selected {
            return None;
        }
        self.selected = selected.clone();
        self.lay_out();
        Some(selected)
    }

    pub fn activate_at_cursor(&mut self) -> Option<Selected> {
        self.activate(self.cursor_row())
    }

    /// From the selection, not the cursor.
    pub fn row_next_to_selected(&self, down: bool) -> usize {
        match self.row_of(&self.selected) {
            Some(row) => step(row, down, self.len()),
            None => 0,
        }
    }

    /// Where the selection is now, as the list was laid out for it.
    pub fn selected_row(&self) -> Option<usize> {
        self.row_of(&self.selected)
    }

    fn cursor_row(&self) -> usize {
        self.row_of(&self.cursor).unwrap_or_default()
    }

    /// A row that is gone gives where `Selected::within` sends it, and a slice in a closed repo
    /// gives the repo's row.
    fn row_of(&self, selected: &Selected) -> Option<usize> {
        let selected = selected.clone().within(&self.histories);
        let row_of =
            |selected: &Selected| self.rows.iter().position(|row| &row.selected == selected);
        row_of(&selected).or_else(|| {
            let repo = selected.repo()?.to_owned();
            row_of(&Selected::new(Some(repo), Slice::Branch))
        })
    }

    fn selected_at(&self, row: usize) -> Option<Selected> {
        self.rows.get(row).map(|row| row.selected.clone())
    }
}

pub fn age(seconds: i64) -> String {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    let ago =
        |n: i64, one: &str, many: &str| format!("{n} {} ago", if n == 1 { one } else { many });
    match seconds {
        s if s < MINUTE => "now".into(),
        s if s < HOUR => format!("{} min ago", s / MINUTE),
        s if s < DAY => ago(s / HOUR, "hour", "hours"),
        s if s < 30 * DAY => ago(s / DAY, "day", "days"),
        s if s < 365 * DAY => ago(s / (30 * DAY), "month", "months"),
        s => ago(s / (365 * DAY), "year", "years"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(hash: &str) -> Commit {
        Commit {
            hash: hash.into(),
            subject: String::new(),
            time: 0,
        }
    }

    fn own(hashes: &[&str]) -> History {
        History {
            commits: hashes.iter().map(|hash| commit(hash)).collect(),
            own: true,
        }
    }

    fn earlier(hashes: &[&str]) -> History {
        History {
            own: false,
            ..own(hashes)
        }
    }

    fn one(history: History) -> Vec<RepoHistory> {
        vec![RepoHistory::new(None, None, history)]
    }

    fn in_repo(name: &str, branch_name: &str, history: History) -> RepoHistory {
        RepoHistory::new(Some(name.into()), Some(branch_name.into()), history)
    }

    #[test]
    fn age_text() {
        assert_eq!(age(-5), "now");
        assert_eq!(age(59), "now");
        assert_eq!(age(120), "2 min ago");
        assert_eq!(age(3600), "1 hour ago");
        assert_eq!(age(5 * 3600), "5 hours ago");
        assert_eq!(age(86400), "1 day ago");
        assert_eq!(age(40 * 86400), "1 month ago");
        assert_eq!(age(800 * 86400), "2 years ago");
    }

    fn subjects(commits: &Commits) -> Vec<(usize, String)> {
        (0..commits.len())
            .map(|row| {
                let text = match commits.row(row) {
                    CommitRow::AllRepos => "all repos".to_owned(),
                    CommitRow::Branch(label) => format!("branch {label}"),
                    CommitRow::LocalChanges => LOCAL_CHANGES.to_owned(),
                    CommitRow::Commit(commit) => commit.hash.clone(),
                };
                (commits.indent(row), text)
            })
            .collect()
    }

    #[test]
    fn branch_with_its_slices_under_it() {
        let commits = Commits::new(Some("feature".into()), own(&["a", "b"]));
        assert_eq!(
            subjects(&commits),
            [
                (0, "branch feature".into()),
                (1, LOCAL_CHANGES.into()),
                (1, "a".into()),
                (1, "b".into()),
            ]
        );
        assert!(commits.is_selected(0) && commits.is_cursor(0));
        let detached = Commits::new(None, own(&["a"]));
        assert!(matches!(detached.row(0), CommitRow::Branch("Branch")));
    }

    #[test]
    fn without_own_commits_local_changes_and_the_earlier_ones() {
        let mut commits = Commits::new(Some("main".into()), earlier(&["a", "b"]));
        assert_eq!(
            subjects(&commits),
            [(0, LOCAL_CHANGES.into()), (0, "a".into()), (0, "b".into()),]
        );
        assert!(commits.is_selected(0) && commits.is_cursor(0));
        assert_eq!(commits.select(2), Some(Selected::commit("b")));
        let empty = Commits::new(Some("main".into()), History::default());
        assert_eq!(subjects(&empty), [(0, LOCAL_CHANGES.into())]);
    }

    #[test]
    fn selects_only_on_change() {
        let mut commits = Commits::new(None, own(&["a", "b"]));
        assert_eq!(commits.select(0), None);
        commits.move_cursor(true);
        assert_eq!(commits.move_cursor(true), 2);
        assert_eq!(commits.activate_at_cursor(), Some(Selected::commit("a")));
        assert_eq!(commits.activate_at_cursor(), None);
        assert!(commits.is_selected(2) && commits.is_cursor(2));
    }

    #[test]
    fn steps_from_the_selection() {
        let mut commits = Commits::new(None, own(&["a", "b"]));
        commits.move_cursor(true);
        commits.move_cursor(true);
        assert_eq!(commits.row_next_to_selected(true), 1);
        assert_eq!(commits.row_next_to_selected(false), 0);
        commits.select(3);
        assert_eq!(commits.row_next_to_selected(true), 3);
    }

    #[test]
    fn cursor_and_selection_survive_a_read() {
        let mut commits = Commits::new(None, own(&["a", "b"]));
        commits.select(3);
        commits.move_cursor(false);
        // A new commit on top moves the rows
        commits.set_commits(one(own(&["c", "a", "b"])), Selected::commit("b"));
        assert!(commits.is_selected(4) && commits.is_cursor(3));
    }

    #[test]
    fn a_commit_that_is_gone_gives_branch() {
        let mut commits = Commits::new(None, own(&["a"]));
        commits.move_cursor(true);
        commits.move_cursor(true);
        commits.set_commits(one(own(&["b"])), Selected::branch());
        assert!(commits.is_cursor(0));
        // Without own commits Branch is hidden, so Local changes instead
        commits.set_commits(one(earlier(&["b"])), Selected::local_changes());
        assert!(commits.is_cursor(0) && commits.is_selected(0));
    }

    #[test]
    fn selection_within_the_commits() {
        let commits = one(own(&["a"]));
        let a = Selected::commit("a");
        assert_eq!(a.clone().within(&commits), a);
        assert_eq!(
            Selected::commit("gone").within(&commits),
            Selected::branch()
        );
        assert_eq!(Selected::branch().within(&commits), Selected::branch());
        assert_eq!(
            Selected::local_changes().within(&commits),
            Selected::local_changes()
        );
        // Without own commits, an earlier commit stays and Branch is gone
        assert_eq!(a.clone().within(&one(earlier(&["a"]))), a);
        assert_eq!(
            Selected::branch().within(&one(earlier(&["a"]))),
            Selected::local_changes()
        );
        assert_eq!(
            a.within(&one(History::default())),
            Selected::local_changes()
        );
    }

    fn workspace() -> Commits {
        let mut clean = in_repo("docs", "main", earlier(&[]));
        clean.has_changes = Some(false);
        let mut api = in_repo("api", "feature", own(&["a"]));
        api.has_changes = Some(true);
        Commits::workspace(
            "work".into(),
            vec![api, clean, in_repo("web", "main", earlier(&["b"]))],
        )
    }

    #[test]
    fn all_repos_is_selected_above_the_open_repos() {
        let commits = workspace();
        assert_eq!(
            subjects(&commits),
            [
                (0, "all repos".into()),
                (0, "branch api · feature".into()),
                (1, LOCAL_CHANGES.into()),
                (1, "a".into()),
                (0, "branch web · main".into()),
                (1, LOCAL_CHANGES.into()),
            ]
        );
        assert!(commits.is_selected(0) && commits.is_cursor(0));
        assert_eq!(commits.branch_label(), "work");
        let lines: Vec<bool> = (0..commits.len())
            .map(|row| commits.line_below(row))
            .collect();
        assert_eq!(lines, [false, true, true, false, true, false]);
        assert_eq!(commits.repo_open(0), None);
        assert_eq!(commits.repo_open(1), Some(true));
        assert_eq!(commits.repo_open(2), None);
    }

    #[test]
    fn a_slice_is_selected_in_its_repo() {
        let mut commits = workspace();
        let a = commits.select(3).unwrap();
        assert_eq!(a, Selected::commit("a").in_repo("api"));
        assert!(
            commits
                .describe_selected()
                .starts_with("In the repo api: Commit a")
        );
        // Stepping on from the last slice goes to the next repo
        let web = commits.select(commits.row_next_to_selected(true));
        assert_eq!(web, Some(Selected::branch().in_repo("web")));
        assert_eq!(commits.len(), 6);
        // All repos, which a read that didn't look at every repo keeps
        assert_eq!(commits.select(0), Some(Selected::branch()));
        commits.set_commits(
            vec![
                in_repo("api", "feature", own(&["a"])),
                in_repo("docs", "main", earlier(&[])),
                in_repo("web", "main", earlier(&["b"])),
            ],
            Selected::branch(),
        );
        assert_eq!(commits.len(), 6);
    }

    #[test]
    fn a_repo_closes_and_opens() {
        let mut commits = workspace();
        commits.select(3).unwrap();
        commits.toggle_repo(1);
        assert_eq!(
            subjects(&commits),
            [
                (0, "all repos".into()),
                (0, "branch api · feature".into()),
                (0, "branch web · main".into()),
                (1, LOCAL_CHANGES.into()),
            ]
        );
        assert_eq!(commits.repo_open(1), Some(false));
        // The selected commit is hidden, so its repo stands for it
        assert!(commits.is_selected(1));
        assert_eq!(commits.row_next_to_selected(true), 2);
        // A click on the repo that stands for it opens it, and the commit is still selected
        assert_eq!(commits.activate(1), None);
        assert_eq!(commits.repo_open(1), Some(true));
        assert!(commits.is_selected(3));
        // A click on a repo selects it, and one more closes it
        let web = commits.len() - 2;
        assert_eq!(
            commits.activate(web),
            Some(Selected::branch().in_repo("web"))
        );
        assert_eq!(commits.activate(web), None);
        assert_eq!(commits.repo_open(web), Some(false));
        // Stepping past the last row leaves the repo as it is
        assert_eq!(commits.row_next_to_selected(true), web);
        assert_eq!(commits.select(web), None);
        assert_eq!(commits.repo_open(web), Some(false));
        commits.toggle_repo(1);
        // A read keeps what is closed
        commits.set_commits(
            vec![
                in_repo("api", "feature", own(&["a"])),
                in_repo("web", "main", earlier(&["b"])),
            ],
            Selected::branch().in_repo("web"),
        );
        assert_eq!(commits.repo_open(1), Some(false));
    }

    #[test]
    fn a_workspace_without_changes_has_nothing_to_select() {
        let mut clean = in_repo("docs", "main", earlier(&[]));
        clean.has_changes = Some(false);
        let mut commits = Commits::workspace("work".into(), vec![clean]);
        assert!(commits.is_empty());
        assert_eq!(commits.move_cursor(true), 0);
        assert_eq!(commits.activate_at_cursor(), None);
        assert_eq!(commits.select(commits.row_next_to_selected(true)), None);
    }

    #[test]
    fn workspace_selection_falls_back() {
        // A commit that is gone gives the repo's Branch, and a repo that is gone all repos
        let a = Selected::commit("a").in_repo("api");
        let histories = vec![in_repo("api", "feature", own(&["c"]))];
        assert_eq!(a.within(&histories), Selected::branch().in_repo("api"));
        assert_eq!(
            Selected::local_changes().in_repo("gone").within(&histories),
            Selected::branch()
        );
        // Merged into the base branch and checked out there, the commit has no row anymore
        let merged = vec![in_repo("api", "main", earlier(&["c"]))];
        assert_eq!(
            Selected::commit("c").in_repo("api").within(&merged),
            Selected::branch().in_repo("api")
        );
    }
}
