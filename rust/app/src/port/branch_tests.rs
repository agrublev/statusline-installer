//! Each fixture repo is built on disk, then the file reading is checked against
//! running git on the same folder. (Fixtures live here, not in rust/app-cases,
//! because git cannot commit a folder named `.git`.)

use std::fs;
use std::path::PathBuf;

use super::{Answer, from_files, from_git, read};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

/// A fresh folder holding `files` (path → text); removed when dropped.
struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!("statusline-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (path, text) in files {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        Self(root)
    }

    fn dir(&self, sub: &str) -> String {
        self.0.join(sub).to_string_lossy().into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A minimal repo at `repo/` whose HEAD is `head`, plus `extra` files.
fn repo(name: &str, head: &str, extra: &[(&str, &str)]) -> Fixture {
    let head = format!("{head}\n");
    let mut files = vec![
        ("repo/.git/HEAD", head.as_str()),
        ("repo/.git/objects/.keep", ""),
        ("repo/.git/refs/heads/.keep", ""),
        ("repo/sub/deep/.keep", ""),
    ];
    files.extend_from_slice(extra);
    Fixture::new(name, &files)
}

/// Asserts the answer matches git, and whether the files answered without it.
fn check(dir: &str, expected: &str, from_files_alone: bool) {
    assert_eq!(from_git(dir), expected, "git itself, in {dir}");
    assert_eq!(read(dir), expected, "the port, in {dir}");
    let answered = !matches!(from_files(dir), Answer::AskGit);
    assert_eq!(answered, from_files_alone, "answered without git, in {dir}");
}

#[test]
fn branch_at_the_root_and_below() {
    let fx = repo("root", "ref: refs/heads/feat/x-1", &[]);
    check(&fx.dir("repo"), "feat/x-1", true);
    check(&fx.dir("repo/sub/deep"), "feat/x-1", true);
}

#[test]
fn detached_head_has_no_branch() {
    let fx = repo("detached", SHA, &[]);
    check(&fx.dir("repo"), "", true);
}

#[test]
fn outside_any_repo_is_empty() {
    let fx = Fixture::new("plain", &[("plain/.keep", "")]);
    check(&fx.dir("plain"), "", true);
}

#[test]
fn linked_worktree_reads_its_own_head() {
    let fx = repo(
        "worktree",
        "ref: refs/heads/main",
        &[
            ("repo/.git/worktrees/wt/HEAD", "ref: refs/heads/wt/y\n"),
            ("repo/.git/worktrees/wt/commondir", "../..\n"),
            ("repo/.git/worktrees/wt/gitdir", "../../../wt/.git\n"),
            ("wt/.git", "gitdir: ../repo/.git/worktrees/wt\n"),
        ],
    );
    check(&fx.dir("wt"), "wt/y", true);
}

#[test]
fn a_tag_with_the_same_name_is_left_to_git() {
    let tag = format!("{SHA}\n");
    let fx = repo(
        "tag",
        "ref: refs/heads/v1",
        &[("repo/.git/refs/tags/v1", &tag)],
    );
    check(&fx.dir("repo"), "heads/v1", false);
}

#[test]
fn a_packed_tag_with_the_same_name_is_left_to_git() {
    let packed = format!("# pack-refs with: peeled fully-peeled sorted \n{SHA} refs/tags/v2\n");
    let fx = repo(
        "packed",
        "ref: refs/heads/v2",
        &[("repo/.git/packed-refs", &packed)],
    );
    check(&fx.dir("repo"), "heads/v2", false);
}

#[test]
fn a_root_level_ref_with_the_same_name_is_left_to_git() {
    let sha = format!("{SHA}\n");
    let fx = repo(
        "rootref",
        "ref: refs/heads/MY_HEAD",
        &[("repo/.git/MY_HEAD", &sha)],
    );
    check(&fx.dir("repo"), "heads/MY_HEAD", false);
}

#[test]
fn a_head_outside_refs_heads_is_left_to_git() {
    let fx = repo("remote", "ref: refs/remotes/origin/main", &[]);
    check(&fx.dir("repo"), "origin/main", false);
}

#[test]
fn a_bare_repo_is_left_to_git() {
    let fx = Fixture::new(
        "bare",
        &[
            ("bare.git/HEAD", "ref: refs/heads/trunk\n"),
            ("bare.git/objects/.keep", ""),
            ("bare.git/refs/.keep", ""),
        ],
    );
    check(&fx.dir("bare.git"), "trunk", false);
}

#[test]
fn a_broken_git_file_is_left_to_git() {
    let fx = Fixture::new("badfile", &[("bad/.git", "nonsense\n")]);
    check(&fx.dir("bad"), "", false);
}

#[test]
fn harmless_git_variables_do_not_force_git() {
    assert!(!super::changes_lookup("GIT_EDITOR"));
    assert!(!super::changes_lookup("GIT_PS1_SHOWDIRTYSTATE"));
    assert!(super::changes_lookup("GIT_DIR"));
    assert!(super::changes_lookup("GIT_CEILING_DIRECTORIES"));
    assert!(!super::changes_lookup("PATH"));
}
