//! A git repo in a temporary folder for the tests, removed when dropped.

use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) struct TempRepo(PathBuf);

impl TempRepo {
    pub(crate) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("jetdiff-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let repo = Self(dir);
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["config", "user.email", "t@t"]);
        repo.git(&["config", "user.name", "t"]);
        repo
    }

    /// `a.rs` on main, then on `feature`: `b.rs` committed and `a.rs` changed but not committed.
    pub(crate) fn feature_branch(name: &str) -> Self {
        let repo = Self::new(name);
        repo.write("a.rs", "fn a() {}\n");
        repo.commit();
        repo.git(&["checkout", "-q", "-b", "feature"]);
        repo.write("b.rs", "fn b() {}\n");
        repo.commit();
        repo.write("a.rs", "fn a() {\n    1;\n}\n");
        repo
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    pub(crate) fn write(&self, path: &str, text: &str) {
        std::fs::write(self.0.join(path), text).unwrap();
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "--no-gpg-sign", "-q", "-m", "c"]);
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
