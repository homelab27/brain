//! Lectura de historial Git en solo lectura.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use brain_core::CommitInfo;

pub fn is_git_repository(root: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

pub fn current_branch(root: &Path) -> Result<String> {
    run_git(root, &["rev-parse", "--abbrev-ref", "HEAD"])
}

pub fn head_commit(root: &Path) -> Result<String> {
    run_git(root, &["rev-parse", "HEAD"])
}

fn run_git(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .context("no se pudo ejecutar git")?;
    if !output.status.success() {
        bail!(
            "git {:?} falló: {}",
            args,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn read_commits(root: &Path, limit: usize) -> Result<Vec<CommitInfo>> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .arg("log")
        .arg(format!("--max-count={limit}"))
        .arg("--format=%H%x1f%P%x1f%an%x1f%aI%x1f%s")
        .output()
        .context("no se pudo ejecutar git")?;
    if !output.status.success() {
        bail!(
            "git log falló: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut commits = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let fields: Vec<&str> = line.split('\u{1f}').collect();
        if fields.len() < 5 {
            continue;
        }
        commits.push(CommitInfo {
            hash: fields[0].to_string(),
            parents: if fields[1].trim().is_empty() {
                Vec::new()
            } else {
                fields[1].split_whitespace().map(str::to_string).collect()
            },
            author: fields[2].to_string(),
            committed_at: fields[3].to_string(),
            summary: fields[4].to_string(),
        });
    }
    Ok(commits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command as StdCommand;

    fn git(root: &Path, args: &[&str]) {
        let status = StdCommand::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    #[test]
    fn reads_commit_history() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init"]);
        fs::write(root.join("file.txt"), "uno").unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "-m", "primer commit"]);
        fs::write(root.join("file.txt"), "dos").unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "-m", "segundo commit"]);

        assert!(is_git_repository(root));
        let commits = read_commits(root, 10).unwrap();
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].summary, "segundo commit");
        assert_eq!(commits[1].summary, "primer commit");
        assert_eq!(commits[0].parents, vec![commits[1].hash.clone()]);
        assert!(!current_branch(root).unwrap().is_empty());
        assert_eq!(head_commit(root).unwrap(), commits[0].hash);
    }
}
