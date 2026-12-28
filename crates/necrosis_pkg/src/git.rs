use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use semver::Version;

use crate::{error, Result};

fn run(dir: &Path, source: &str, args: &[&str]) -> Result<String> {
    let protocols = if Path::new(source).is_absolute() {
        "file"
    } else {
        "https:ssh"
    };
    let mut git = Command::new("git");
    // A parent Git hook may export these. Package operations always target
    // their own scratch repository, including when invoked from that hook.
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    ] {
        git.env_remove(var);
    }
    if args[0] == "checkout" {
        // Ignore host-configured content filters for the untrusted tree.
        git.env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_CONFIG_PARAMETERS");
    }
    let output = git
        .current_dir(dir)
        .env("GIT_ALLOW_PROTOCOL", protocols)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .map_err(|e| format!("running git {}: {e}", args[0]))?;
    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            args[0],
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("invalid Git output: {e}"))
}

pub(crate) fn revision(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|c| c.is_ascii_hexdigit())
}

pub(crate) fn releases(dir: &Path, source: &str) -> Result<Vec<(Version, String)>> {
    let refs = run(dir, source, &["ls-remote", "--tags", "--", source])?;
    let mut tags = BTreeMap::new();
    for line in refs.lines() {
        let Some((hash, tag)) = line.split_once("\trefs/tags/") else {
            continue;
        };
        let (tag, peeled) = tag.strip_suffix("^{}").map_or((tag, false), |s| (s, true));
        let Ok(version) = Version::parse(tag.strip_prefix('v').unwrap_or(tag)) else {
            continue;
        };
        if revision(hash) && (peeled || !tags.contains_key(&version)) {
            tags.insert(version, hash.to_owned());
        }
    }
    Ok(tags.into_iter().rev().collect())
}

pub(crate) fn checkout(cache: &Path, source: &str, rev: &str) -> Result<PathBuf> {
    if !revision(rev) {
        return Err(format!("invalid git commit {rev:?}"));
    }
    let path = cache.join(rev);
    if path.is_dir() {
        return Ok(path);
    }
    let temp = tempfile::tempdir_in(cache).map_err(|e| error(cache, e))?;
    let dir = temp.path();
    let object_format = if rev.len() == 64 {
        "--object-format=sha256"
    } else {
        "--object-format=sha1"
    };
    run(dir, source, &["init", "-q", "--template=", object_format])?;
    run(
        dir,
        source,
        &[
            "fetch",
            "-q",
            "--no-recurse-submodules",
            "--no-tags",
            "--depth=1",
            "--",
            source,
            rev,
        ],
    )?;
    let commit = run(dir, source, &["rev-parse", "FETCH_HEAD^{commit}"])?;
    if commit.trim() != rev {
        return Err(format!(
            "expected git commit {rev}, received {}",
            commit.trim()
        ));
    }
    // Disallow links to paths outside the cache and unmaterialized submodules.
    let tree = run(dir, source, &["ls-tree", "-r", rev])?;
    if tree
        .lines()
        .any(|line| !line.starts_with("100644 ") && !line.starts_with("100755 "))
    {
        return Err(format!("package {source} contains a symlink or submodule"));
    }
    run(dir, source, &["checkout", "-q", "--detach", rev])?;
    fs::remove_dir_all(dir.join(".git")).map_err(|e| error(dir, e))?;
    // Projects share the checkout, so it is complete and protected before it
    // gets its name.
    protect(dir).map_err(|e| error(dir, e))?;
    if let Err(e) = fs::rename(dir, &path) {
        // Another process was faster.
        if !path.is_dir() {
            return Err(error(&path, e));
        }
    }
    Ok(path)
}

/// Makes the files below `folder` read-only. The folders stay writable for their
/// user, so that the checkout can be removed.
fn protect(folder: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    }
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            protect(&path)?;
        } else {
            let mut permissions = entry.metadata()?.permissions();
            permissions.set_readonly(true);
            fs::set_permissions(path, permissions)?;
        }
    }
    Ok(())
}
