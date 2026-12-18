//! A workspace: a folder that is not in a git repo, with git repos in its subfolders.

use std::path::{Path, PathBuf};

use crate::toplevel;

/// The repos directly in `dir`, sorted by name, when `dir` is a workspace. `None` when `dir` is in a
/// repo itself, or has no repos in it.
pub fn workspace_repos(dir: &Path) -> Option<Vec<PathBuf>> {
    if toplevel(dir).is_ok() {
        return None;
    }
    let mut repos: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        // `.git` is a folder in a repo and a file in a worktree. One git can't read, like a worktree
        // whose repo is gone, is left out so it doesn't fail the others
        .filter(|path| path.is_dir() && path.join(".git").exists() && toplevel(path).is_ok())
        .collect();
    repos.sort();
    (!repos.is_empty()).then_some(repos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_repo::TempRepo;

    #[test]
    fn repos_in_the_subfolders() {
        let workspace = std::env::temp_dir().join(format!("jetdiff-git-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&workspace);
        std::fs::create_dir_all(workspace.join("not-a-repo")).unwrap();
        std::fs::create_dir_all(workspace.join("broken")).unwrap();
        std::fs::write(workspace.join("broken/.git"), "gitdir: /gone\n").unwrap();
        let b = TempRepo::at(workspace.join("b"));
        let a = TempRepo::at(workspace.join("a"));
        assert_eq!(
            workspace_repos(&workspace),
            Some(vec![a.0.clone(), b.0.clone()])
        );
        assert_eq!(workspace_repos(&a.0), None);
        assert_eq!(workspace_repos(&workspace.join("not-a-repo")), None);
        drop((a, b));
        std::fs::remove_dir_all(&workspace).unwrap();
    }
}
