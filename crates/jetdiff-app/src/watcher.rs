//! Collects changed paths, and whether HEAD moved, until it has been quiet. The UI asks with `take`.
//! In a workspace each repo is watched, and the paths get the repo's name in front.

use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jetdiff_git::{GitDirs, Repo};

use crate::repos::Repos;
use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};

/// A save step gives many events close together.
const QUIET: Duration = Duration::from_millis(300);
/// Reports even if something writes all the time, like a build.
const MAX_WAIT: Duration = Duration::from_secs(2);
pub const POLL: Duration = Duration::from_millis(100);

#[derive(Default)]
struct Pending {
    paths: Vec<PathBuf>,
    head_moved: bool,
    first: Option<Instant>,
    last: Option<Instant>,
}

impl Pending {
    fn ready(&self, now: Instant) -> bool {
        match (self.first, self.last) {
            (Some(first), Some(last)) => now - last >= QUIET || now - first >= MAX_WAIT,
            _ => false,
        }
    }
}

/// What the watcher saw.
#[derive(Debug, PartialEq, Eq)]
pub enum DiskChange {
    /// Relative to the root, with `/` as separator, as git writes them. In a workspace with the
    /// repo's name in front.
    Files(Vec<String>),
    /// A commit, amend, reset or rebase. Files that changed at the same time are read too.
    HeadMoved,
}

pub struct Watcher {
    /// Each repo's root, with its name in a workspace.
    roots: Vec<(Option<String>, PathBuf)>,
    pending: Arc<Mutex<Pending>>,
    _watchers: Vec<RecommendedWatcher>,
}

impl Watcher {
    pub fn new(repos: &Repos) -> Result<Self, String> {
        let pending = Arc::new(Mutex::new(Pending::default()));
        let mut roots = Vec::new();
        let mut watchers = Vec::new();
        for (name, repo) in repos.each() {
            watchers.push(watch(repo, pending.clone())?);
            roots.push((name.map(str::to_owned), repo.root().to_owned()));
        }
        Ok(Self {
            roots,
            pending,
            _watchers: watchers,
        })
    }

    pub fn take(&self) -> Option<DiskChange> {
        let pending = {
            let mut pending = self.pending.lock().unwrap();
            if !pending.ready(Instant::now()) {
                return None;
            }
            mem::take(&mut *pending)
        };
        Some(if pending.head_moved {
            DiskChange::HeadMoved
        } else {
            DiskChange::Files(relative(&self.roots, pending.paths))
        })
    }
}

/// The git folders are ignored, since git itself writes there when we read, except for HEAD and
/// the current branch. In a worktree they are outside the root, so they are watched too.
fn watch(repo: &Repo, sink: Arc<Mutex<Pending>>) -> Result<RecommendedWatcher, String> {
    let root = repo.root().to_owned();
    let git_dirs = repo.git_dirs()?;
    let folders = watched(&root, &git_dirs);
    // The `.git` file of a worktree
    let dot_git = root.join(".git");
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(event) = res else { return };
        // inotify reports reads, and our own reading would cause a new autoreload
        if event.kind.is_access() {
            return;
        }
        let (git_paths, paths): (Vec<_>, Vec<_>) = event
            .paths
            .into_iter()
            .partition(|path| path.starts_with(&dot_git) || git_dirs.contains(path));
        let head_moved = !git_paths.is_empty() && git_dirs.head_moved(&git_paths);
        if paths.is_empty() && !head_moved {
            return;
        }
        let now = Instant::now();
        let mut pending = sink.lock().unwrap();
        pending.paths.extend(paths);
        pending.head_moved |= head_moved;
        pending.first.get_or_insert(now);
        pending.last = Some(now);
    })
    .map_err(|e| e.to_string())?;
    for folder in folders {
        watcher
            .watch(&folder, RecursiveMode::Recursive)
            .map_err(|e| e.to_string())?;
    }
    Ok(watcher)
}

/// The root, and the git folders that are not inside a folder already watched.
fn watched(root: &Path, git_dirs: &GitDirs) -> Vec<PathBuf> {
    let mut folders = vec![root.to_owned()];
    for folder in git_dirs.folders() {
        if !folders.iter().any(|watched| folder.starts_with(watched)) {
            folders.push(folder.to_owned());
        }
    }
    folders
}

/// With `/` as separator, as git writes them, and the repo's name in front in a workspace.
fn relative(roots: &[(Option<String>, PathBuf)], paths: Vec<PathBuf>) -> Vec<String> {
    let mut rel: Vec<String> = paths
        .iter()
        .filter_map(|path| {
            roots.iter().find_map(|(name, root)| {
                let path = path.strip_prefix(root).ok()?.to_str()?;
                let path = path.replace(std::path::MAIN_SEPARATOR, "/");
                Some(match name {
                    Some(name) => format!("{name}/{path}"),
                    None => path,
                })
            })
        })
        .collect();
    rel.sort();
    rel.dedup();
    rel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_until_quiet() {
        let t0 = Instant::now();
        let mut p = Pending::default();
        assert!(!p.ready(t0));
        p.first = Some(t0);
        p.last = Some(t0);
        assert!(!p.ready(t0 + QUIET / 2));
        assert!(p.ready(t0 + QUIET));
        p.last = Some(t0 + MAX_WAIT - QUIET / 2);
        assert!(!p.ready(t0 + MAX_WAIT - POLL));
        assert!(p.ready(t0 + MAX_WAIT));
    }

    #[test]
    fn paths_relative_to_root() {
        let root = Path::new("/r");
        let paths = vec![
            "/r/b/x.rs".into(),
            "/other/y".into(),
            "/r/a.rs".into(),
            "/r/a.rs".into(),
        ];
        assert_eq!(relative(&[(None, root.into())], paths), ["a.rs", "b/x.rs"]);
    }

    #[test]
    fn paths_in_a_workspace_get_the_repo_name() {
        let roots = [
            (Some("api".to_owned()), PathBuf::from("/w/api")),
            (Some("web".to_owned()), PathBuf::from("/w/web")),
        ];
        let paths = vec!["/w/web/a.ts".into(), "/w/api/b.rs".into(), "/w/c".into()];
        assert_eq!(relative(&roots, paths), ["api/b.rs", "web/a.ts"]);
    }
}
