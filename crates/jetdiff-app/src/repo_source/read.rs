//! Reading a repo source again in the background: why, the job and what it read.

use std::path::PathBuf;
use std::thread;

use jetdiff_files::ChangedFile;
use jetdiff_git::{History, Repo};

use crate::commits::{RepoHistory, Selected, Slice};
use crate::repos::Repos;

/// What jetdiff was started on, which decides what a read gives.
#[derive(Clone)]
pub(super) enum Opened {
    /// Branch, with the commit list to pick a slice of it. One repo, or the repos in a workspace.
    Branch(Vec<RepoRoot>),
    /// As resolved at startup, so a source reload gives the same commit, also for a branch name or
    /// `HEAD~1`.
    Commit(Repo),
    PullRequest,
}

/// A folder in a repo, and in a workspace the repo's folder name.
#[derive(Clone)]
pub(super) struct RepoRoot {
    pub(super) name: Option<String>,
    pub(super) folder: PathBuf,
}

/// Why a repo source is read again.
pub(super) enum Trigger {
    /// The paths the watcher saw change.
    FilesChanged(Vec<String>),
    /// A commit, amend, reset or rebase.
    HeadMoved,
    SelectionChanged,
    RolledBack,
    SourceReload,
}

pub struct RepoRead {
    pub(super) trigger: Trigger,
    /// What was read. Not always what was asked for, if its row is gone.
    pub(super) selected: Selected,
    pub(super) repos: Repos,
    pub(super) changed_files: Vec<ChangedFile>,
    pub(super) histories: Vec<RepoHistory>,
}

impl RepoRead {
    fn new(
        trigger: Trigger,
        selected: Selected,
        repos: Repos,
        histories: Vec<RepoHistory>,
    ) -> Result<Self, String> {
        let changed_files = repos.changed_files()?;
        Ok(Self {
            trigger,
            selected,
            repos,
            changed_files,
            histories,
        })
    }
}

pub struct ReadJob {
    pub(super) opened: Opened,
    pub(super) selected: Selected,
    pub(super) trigger: Trigger,
}

impl ReadJob {
    pub fn run(self) -> Result<RepoRead, String> {
        let Self {
            opened,
            selected,
            trigger,
        } = self;
        match opened {
            Opened::Branch(roots) => read_branch(&roots, selected, trigger),
            Opened::Commit(repo) => RepoRead::new(trigger, selected, Repos::one(repo), Vec::new()),
            Opened::PullRequest => Err("A pull request can't be reloaded yet".into()),
        }
    }
}

/// The commit list is read again every time, since a commit or rebase changes it. In a workspace
/// every repo is read for it, and the repos at the same time.
fn read_branch(
    roots: &[RepoRoot],
    selected: Selected,
    trigger: Trigger,
) -> Result<RepoRead, String> {
    let branches: Vec<Result<(Repo, History), String>> = thread::scope(|s| {
        let reads: Vec<_> = roots
            .iter()
            .map(|root| s.spawn(|| branch_with_history(root)))
            .collect();
        reads.into_iter().map(|read| read.join().unwrap()).collect()
    });
    let mut read_branches = Vec::new();
    for (root, branch) in roots.iter().zip(branches) {
        read_branches.push((root, branch?));
    }
    let histories: Vec<RepoHistory> = read_branches
        .iter()
        .map(|(root, (branch, history))| {
            RepoHistory::new(root.name.clone(), branch.branch_name(), history.clone())
        })
        .collect();
    let selected = selected.within(&histories);
    let mut members = Vec::new();
    for (root, (branch, _)) in read_branches {
        if selected.repo().is_some() && selected.repo() != root.name.as_deref() {
            continue;
        }
        let repo = match selected.slice() {
            Slice::Branch => branch,
            Slice::LocalChanges => Repo::local_changes(&root.folder)?,
            Slice::Commit(hash) => Repo::commit(&root.folder, hash)?,
        };
        members.push((root.name.clone(), repo));
    }
    let repos = Repos::new(members);
    let changed_files = repos.changed_files()?;
    let mut histories = histories;
    if *selected.slice() == Slice::Branch {
        for history in &mut histories {
            history.has_changes = has_changes(history, &selected, &changed_files);
        }
    }
    Ok(RepoRead {
        trigger,
        selected,
        repos,
        changed_files,
        histories,
    })
}

/// In a workspace, whether a repo that was read as Branch has changed files.
fn has_changes(
    history: &RepoHistory,
    selected: &Selected,
    changed_files: &[ChangedFile],
) -> Option<bool> {
    let name = history.name.as_deref()?;
    if selected.repo().is_some_and(|repo| repo != name) {
        return None;
    }
    let prefix = format!("{name}/");
    Some(
        changed_files
            .iter()
            .any(|file| file.path.starts_with(&prefix)),
    )
}

fn branch_with_history(root: &RepoRoot) -> Result<(Repo, History), String> {
    let branch = Repo::branch(&root.folder).map_err(|e| in_repo(root, e))?;
    let history = branch.commits().map_err(|e| in_repo(root, e))?;
    Ok((branch, history))
}

/// In a workspace the error says which repo it is from.
fn in_repo(root: &RepoRoot, error: String) -> String {
    match &root.name {
        Some(name) => format!("{name}: {error}"),
        None => error,
    }
}
