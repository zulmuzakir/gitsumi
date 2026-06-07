use std::process::Command;

use crate::error::GitError;

pub fn execute_commit(message: &str) -> Result<(), GitError> {
    let output = Command::new("git")
        .args(["commit", "-m", message])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(GitError::ExecutionFailed(stderr.to_string()));
    }

    Ok(())
}

pub fn execute_commit_with_body(subject: &str, body: &str) -> Result<(), GitError> {
    let full_message = format!("{subject}\n\n{body}");
    execute_commit(&full_message)
}
