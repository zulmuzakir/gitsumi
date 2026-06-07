use std::process::Command;

use crate::error::GitError;

pub fn is_git_repo() -> Result<bool, GitError> {
    let output = Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    Ok(output.status.success())
}

pub fn has_staged_changes() -> Result<bool, GitError> {
    let output = Command::new("git")
        .args(["diff", "--cached", "--quiet"])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    Ok(!output.status.success())
}

pub fn get_staged_diff() -> Result<String, GitError> {
    if !is_git_repo()? {
        return Err(GitError::NotGitRepo);
    }

    if !has_staged_changes()? {
        return Err(GitError::NoStagedChanges);
    }

    let output = Command::new("git")
        .args(["diff", "--cached", "--no-color", "--stat=200"])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    let stat_output = String::from_utf8_lossy(&output.stdout);

    let output = Command::new("git")
        .args(["diff", "--cached", "--no-color"])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    let diff = String::from_utf8_lossy(&output.stdout);

    if diff.trim().is_empty() {
        return Err(GitError::EmptyDiff);
    }

    Ok(format!("{stat_output}\n{diff}"))
}

pub fn get_unstaged_diff() -> Result<String, GitError> {
    if !is_git_repo()? {
        return Err(GitError::NotGitRepo);
    }

    let output = Command::new("git")
        .args(["diff", "--no-color"])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    let diff = String::from_utf8_lossy(&output.stdout);

    if diff.trim().is_empty() {
        return Err(GitError::EmptyDiff);
    }

    Ok(diff.to_string())
}

pub fn get_all_diff() -> Result<String, GitError> {
    if !is_git_repo()? {
        return Err(GitError::NotGitRepo);
    }

    let output = Command::new("git")
        .args(["diff", "HEAD", "--no-color", "--stat=200"])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    let stat_output = String::from_utf8_lossy(&output.stdout);

    let output = Command::new("git")
        .args(["diff", "HEAD", "--no-color"])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    let diff = String::from_utf8_lossy(&output.stdout);

    if diff.trim().is_empty() {
        return Err(GitError::EmptyDiff);
    }

    Ok(format!("{stat_output}\n{diff}"))
}

pub fn stage_all() -> Result<(), GitError> {
    let output = Command::new("git")
        .args(["add", "-A"])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(GitError::ExecutionFailed(stderr.to_string()));
    }

    Ok(())
}
