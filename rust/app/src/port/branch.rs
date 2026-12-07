//! `git -C <dir> --no-optional-locks symbolic-ref --short -q HEAD`, answered from the
//! files in `.git` when the answer is plain, and by running git whenever it might not be.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What the files say: a branch, no branch, or "ask git".
enum Answer {
    Branch(String),
    None,
    AskGit,
}

/// The branch checked out in `dir`, or '' outside a repo or on a detached HEAD.
pub fn read(dir: &str) -> String {
    match from_files(dir) {
        Answer::Branch(name) => name,
        Answer::None => String::new(),
        Answer::AskGit => from_git(dir),
    }
}

fn from_git(dir: &str) -> String {
    let output = Command::new("git")
        .args([
            "-C",
            dir,
            "--no-optional-locks",
            "symbolic-ref",
            "--short",
            "-q",
            "HEAD",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let Ok(output) = output else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&output.stdout).replace('\0', "");
    text.trim_end_matches('\n').to_string()
}

fn from_files(dir: &str) -> Answer {
    // A GIT_* variable may change discovery (GIT_DIR, GIT_CEILING_DIRECTORIES, ...);
    // only the ones known not to touch it are let through.
    if std::env::vars_os().any(|(key, _)| changes_lookup(&key.to_string_lossy())) {
        return Answer::AskGit;
    }
    // SAFETY: geteuid has no preconditions and cannot fail.
    let euid = unsafe { libc::geteuid() };
    if euid == 0 {
        return Answer::AskGit; // git's ownership rules differ under sudo.
    }
    let Ok(start) = fs::canonicalize(dir) else {
        return Answer::AskGit;
    };
    let Ok(device) = fs::metadata(&start).map(|meta| meta.dev()) else {
        return Answer::AskGit;
    };
    for folder in start.ancestors() {
        match fs::metadata(folder) {
            Ok(meta) if meta.dev() == device => {}
            Ok(_) => return Answer::None, // git stops at a filesystem boundary.
            Err(_) => return Answer::AskGit,
        }
        if folder.join("HEAD").exists() {
            return Answer::AskGit; // Maybe a bare repo or inside a git folder.
        }
        let dot_git = folder.join(".git");
        match fs::symlink_metadata(&dot_git) {
            Ok(_) => return from_repo(folder, &dot_git, euid),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Answer::AskGit,
        }
    }
    Answer::None
}

fn from_repo(worktree: &Path, dot_git: &Path, euid: u32) -> Answer {
    let owned = |path: &Path| fs::metadata(path).is_ok_and(|meta| meta.uid() == euid);
    let Some(git_dir) = git_dir_of(dot_git) else {
        return Answer::AskGit;
    };
    let common = common_dir(&git_dir);
    let valid = git_dir.join("HEAD").is_file()
        && common.join("objects").is_dir()
        && common.join("refs").is_dir();
    if !valid || !owned(worktree) || !owned(&git_dir) {
        return Answer::AskGit;
    }
    let head_path = git_dir.join("HEAD");
    if fs::symlink_metadata(&head_path).map_or(true, |meta| !meta.is_file()) {
        return Answer::AskGit;
    }
    let Ok(head) = fs::read_to_string(&head_path) else {
        return Answer::AskGit;
    };
    let head = head.trim_end();
    if is_object_id(head) {
        return Answer::None;
    }
    match head.strip_prefix("ref: refs/heads/") {
        Some(name)
            if !name.is_empty() && name != ".invalid" && !is_ambiguous(name, &git_dir, &common) =>
        {
            Answer::Branch(name.to_string())
        }
        _ => Answer::AskGit,
    }
}

/// The folder `.git` names: itself, or the target of a `gitdir: <path>` file.
fn git_dir_of(dot_git: &Path) -> Option<PathBuf> {
    let meta = fs::metadata(dot_git).ok()?;
    if meta.is_dir() {
        return Some(dot_git.to_path_buf());
    }
    let text = fs::read_to_string(dot_git).ok()?;
    let target = text.strip_prefix("gitdir: ")?.trim_end();
    if target.is_empty() || target.contains('\n') {
        return None;
    }
    Some(dot_git.parent()?.join(target))
}

/// A linked worktree keeps its shared refs and objects where `commondir` points.
fn common_dir(git_dir: &Path) -> PathBuf {
    match fs::read_to_string(git_dir.join("commondir")) {
        Ok(text) => git_dir.join(text.trim_end()),
        Err(_) => git_dir.to_path_buf(),
    }
}

/// GIT_* variables that never change which repo or ref `symbolic-ref` reads.
const HARMLESS: &[&str] = &[
    "GIT_EDITOR",
    "GIT_SEQUENCE_EDITOR",
    "GIT_PAGER",
    "GIT_ASKPASS",
    "GIT_TERMINAL_PROMPT",
    "GIT_SSH",
    "GIT_SSH_COMMAND",
    "GIT_MERGE_AUTOEDIT",
    "GIT_AUTHOR_NAME",
    "GIT_AUTHOR_EMAIL",
    "GIT_AUTHOR_DATE",
    "GIT_COMMITTER_NAME",
    "GIT_COMMITTER_EMAIL",
    "GIT_COMMITTER_DATE",
];

fn changes_lookup(key: &str) -> bool {
    key.starts_with("GIT_") && !HARMLESS.contains(&key) && !key.starts_with("GIT_PS1_")
}

fn is_object_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64)
        && text
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Whether `--short` could print something other than the bare name: a ref spelled
/// the same in a rule git tries first (`<name>`, `refs/<name>`, `refs/tags/<name>`).
fn is_ambiguous(name: &str, git_dir: &Path, common: &Path) -> bool {
    let rivals = [format!("refs/{name}"), format!("refs/tags/{name}")];
    let loose = git_dir.join(name).exists()
        || common.join(name).exists()
        || rivals
            .iter()
            .any(|rival| common.join(rival).exists() || git_dir.join(rival).exists());
    loose || packed(common, &rivals)
}

fn packed(common: &Path, rivals: &[String]) -> bool {
    let Ok(text) = fs::read_to_string(common.join("packed-refs")) else {
        return false;
    };
    text.lines()
        .filter_map(|line| line.split_once(' ').map(|(_, refname)| refname))
        .any(|refname| {
            rivals
                .iter()
                .any(|rival| rival.eq_ignore_ascii_case(refname))
        })
}

#[cfg(test)]
#[path = "branch_tests.rs"]
mod tests;
