use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub(super) const RELEASES: &str = "https://github.com/akemkers/jetdiff/releases";
const DAY: Duration = Duration::from_secs(86400);
const INSTALL: &str = include_str!("../../../../scripts/install.sh");

fn home() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let macos = exe.parent()?;
    let bundle = macos.parent()?.parent()?;
    (bundle.join("Contents/MacOS/jetdiff") == exe && bundle.file_name()? == "jetdiff.app")
        .then_some(bundle.parent()?.to_owned())
}

fn version(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.split('.');
    let mut numbers = [0; 3];
    for number in &mut numbers {
        let part = parts.next()?;
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

fn latest() -> Option<String> {
    let output = Command::new("curl")
        .args([
            "-q",
            "-fsSLI",
            "--max-time",
            "5",
            "-o",
            "/dev/null",
            "-w",
            "%{url_effective}",
        ])
        .arg(format!("{RELEASES}/latest"))
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let url = String::from_utf8(output.stdout).ok()?;
    Some(url.strip_prefix(&format!("{RELEASES}/tag/v"))?.to_owned())
}

fn lock() -> Option<File> {
    let file = File::options()
        .create(true)
        .append(true)
        .open(home()?.join(".jetdiff-update-lock"))
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
}

pub(super) fn check(current: &str) -> Option<String> {
    let _lock = lock()?;
    cached_update(current, &home()?.join(".jetdiff-update-check"), latest)
}

fn cached_update(
    current: &str,
    cache: &Path,
    fetch: impl FnOnce() -> Option<String>,
) -> Option<String> {
    let fresh = fs::metadata(cache)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < DAY);
    let candidate = if fresh {
        fs::read_to_string(cache).ok()?
    } else {
        let candidate = fetch().unwrap_or_default();
        fs::write(cache, &candidate).ok()?;
        candidate
    };
    (version(&candidate)? > version(current)?).then_some(candidate)
}

pub(super) fn dismiss() {
    if let Some(dir) = home() {
        let _ = fs::write(dir.join(".jetdiff-update-check"), "");
    }
}

pub(super) fn install(candidate: &str) -> Option<()> {
    let _lock = lock()?;
    let status = Command::new("sh")
        .args(["-c", INSTALL, "jetdiff", "--update-app"])
        .env("JETDIFF_HOME", home()?)
        .env("JETDIFF_RELEASES", RELEASES)
        .env("JETDIFF_VERSION", format!("v{candidate}"))
        .status()
        .ok()?;
    status.success().then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuses_the_check_until_the_next_day() {
        let dir = crate::temp_repo::TempRepo::new("update-cache");
        let cache = dir.path().join("check");
        let check = |current| cached_update(current, &cache, || panic!("unexpected request"));
        let latest = cached_update("0.3.0", &cache, || Some("0.4.0".into()));
        assert_eq!(latest.as_deref(), Some("0.4.0"));
        assert_eq!(check("0.3.0"), latest);
        assert_eq!(check("0.4.0"), None);
        assert_eq!(check("0.5.0"), None);

        fs::write(&cache, "").unwrap();
        assert_eq!(check("0.3.0"), None);
        File::options()
            .write(true)
            .open(&cache)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - DAY)
            .unwrap();
        assert_eq!(
            cached_update("0.3.0", &cache, || Some("0.4.0".into())),
            latest
        );
    }

    #[test]
    fn compares_numeric_versions() {
        assert!(version("0.10.0").unwrap() > version("0.9.9").unwrap());
        for invalid in ["1.2", "1.2.3.4", "1.2.3-beta", "1.2.+3", "1..3"] {
            assert_eq!(version(invalid), None);
        }
    }
}
