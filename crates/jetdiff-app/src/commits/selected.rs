//! What is selected in the commit list, and where it goes when its row is gone.

use jetdiff_git::History;

use super::RepoHistory;

/// What is selected in the commit list, and so what the repo source reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selected {
    /// In a workspace, the repo the slice is in. `None` is Branch in every repo, or the slice in
    /// the only repo.
    repo: Option<String>,
    slice: Slice,
}

/// Branch, or one of its slices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Slice {
    Branch,
    LocalChanges,
    Commit(String),
}

impl Selected {
    pub(crate) fn branch() -> Self {
        Self::new(None, Slice::Branch)
    }

    #[cfg(test)]
    pub(crate) fn local_changes() -> Self {
        Self::new(None, Slice::LocalChanges)
    }

    #[cfg(test)]
    pub(crate) fn commit(hash: impl Into<String>) -> Self {
        Self::new(None, Slice::Commit(hash.into()))
    }

    pub(crate) fn new(repo: Option<String>, slice: Slice) -> Self {
        Self { repo, slice }
    }

    #[cfg(test)]
    /// The same slice in the repo of a workspace.
    pub(crate) fn in_repo(self, repo: &str) -> Self {
        Self::new(Some(repo.to_owned()), self.slice)
    }

    pub(crate) fn repo(&self) -> Option<&str> {
        self.repo.as_deref()
    }

    pub(crate) fn slice(&self) -> &Slice {
        &self.slice
    }

    /// Where the selection goes when its row is gone: to Branch, or to Local changes when the
    /// repo has no commits of its own and Branch is hidden. In a workspace each repo keeps its
    /// Branch row, and a repo that is gone gives Branch in every repo.
    pub(crate) fn within(self, histories: &[RepoHistory]) -> Self {
        let in_workspace = histories.iter().any(|history| history.name.is_some());
        let Some(repo) = self.repo else {
            return match histories.first() {
                Some(first) if !in_workspace => {
                    Self::new(None, self.slice.within(&first.history, false))
                }
                _ => Self::branch(),
            };
        };
        match histories
            .iter()
            .find(|history| history.name.as_deref() == Some(&repo))
        {
            Some(history) => Self::new(Some(repo), self.slice.within(&history.history, true)),
            None => Self::branch(),
        }
    }
}

impl Slice {
    /// Outside a workspace Branch is the same as Local changes when the repo has no commits of its
    /// own, and then its row is hidden. In a workspace Branch is always there, and only own commits
    /// have rows.
    fn within(self, history: &History, in_workspace: bool) -> Self {
        let has_branch_row = history.own || in_workspace;
        let has_commit_rows = history.own || !in_workspace;
        match self {
            Self::Commit(hash)
                if has_commit_rows && history.commits.iter().any(|commit| commit.hash == hash) =>
            {
                Self::Commit(hash)
            }
            Self::Commit(_) | Self::Branch if has_branch_row => Self::Branch,
            Self::Commit(_) | Self::Branch | Self::LocalChanges => Self::LocalChanges,
        }
    }
}
