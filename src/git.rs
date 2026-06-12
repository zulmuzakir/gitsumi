use std::process::Command;

use crate::error::GitError;

/// Checks if the current directory is inside a git repository.
///
/// # Errors
/// Returns [`GitError::ExecutionFailed`] if git cannot be executed.
pub fn is_git_repo() -> Result<bool, GitError> {
    let output = Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    Ok(output.status.success())
}

/// Checks if there are staged changes in the index.
///
/// # Errors
/// Returns [`GitError::ExecutionFailed`] if git cannot be executed.
pub fn has_staged_changes() -> Result<bool, GitError> {
    let output = Command::new("git")
        .args(["diff", "--cached", "--quiet"])
        .output()
        .map_err(|e| GitError::ExecutionFailed(e.to_string()))?;

    Ok(!output.status.success())
}

/// Returns the staged diff with file stats.
///
/// # Errors
/// Returns [`GitError::NotGitRepo`] if outside a repo, [`GitError::NoStagedChanges`]
/// if nothing is staged, [`GitError::EmptyDiff`] if the diff is blank,
/// or [`GitError::ExecutionFailed`] if git cannot be executed.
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
/// Returns the full diff against HEAD with file stats.
///
/// # Errors
/// Returns [`GitError::NotGitRepo`] if outside a repo, [`GitError::EmptyDiff`]
/// if the diff is blank, or [`GitError::ExecutionFailed`] if git cannot be executed.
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

/// Stages all changes via `git add -A`.
///
/// # Errors
/// Returns [`GitError::ExecutionFailed`] if git fails.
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

const IGNORED_PATTERNS: &[&str] = &[
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "Cargo.lock",
    "go.sum",
    "poetry.lock",
    "Gemfile.lock",
    "composer.lock",
    ".min.js",
    ".min.css",
    ".generated.",
    ".pb.go",
    ".graphql.generated.",
];

const MAX_DIFF_SIZE: usize = 100_000;
const LARGE_DIFF_THRESHOLD: usize = 10_000;
const MAX_FILE_DIFF_SIZE: usize = 10_000;

/// Filters out lockfiles and minified files from a diff.
#[must_use]
pub fn filter_diff(diff: &str) -> String {
    let mut result = String::with_capacity(diff.len());
    let mut current_file;
    let mut current_chunk = String::new();
    let mut in_ignored_file = false;

    for line in diff.lines() {
        if line.starts_with("diff --git") {
            if !current_chunk.is_empty() && !in_ignored_file {
                result.push_str(&current_chunk);
                result.push('\n');
            }
            current_chunk = line.to_string();
            current_chunk.push('\n');
            current_file = extract_filename(line);
            in_ignored_file = is_ignored_file(&current_file);
        } else if !in_ignored_file && current_chunk.len() < MAX_FILE_DIFF_SIZE {
            current_chunk.push_str(line);
            current_chunk.push('\n');
        }
    }

    if !current_chunk.is_empty() && !in_ignored_file {
        result.push_str(&current_chunk);
    }

    result
}

/// Truncates large diffs to a manageable size.
#[must_use]
pub fn truncate_diff(diff: &str) -> String {
    let byte_size = diff.len();

    if byte_size <= LARGE_DIFF_THRESHOLD {
        return diff.to_string();
    }

    if byte_size > MAX_DIFF_SIZE {
        let lines: Vec<&str> = diff.lines().collect();
        let stat_lines: Vec<&str> = lines
            .iter()
            .filter(|l| !l.starts_with("diff --git") && !l.starts_with("@@"))
            .take(50)
            .copied()
            .collect();

        let mut result = String::from("Large diff detected. Showing file summary:\n\n");
        for line in &stat_lines {
            result.push_str(line);
            result.push('\n');
        }
        result.push_str("\n---\nDiff was truncated. Committing based on file changes summary.\n");
        return result;
    }

    diff.to_string()
}

fn extract_filename(diff_line: &str) -> String {
    let parts: Vec<&str> = diff_line.split_whitespace().collect();
    parts
        .get(3)
        .map(|s| s.trim_start_matches("b/").to_string())
        .unwrap_or_default()
}

fn is_ignored_file(filename: &str) -> bool {
    IGNORED_PATTERNS
        .iter()
        .any(|pattern| filename.contains(pattern))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_filename_should_parse_diff_header() {
        let line = "diff --git a/src/main.rs b/src/main.rs";
        assert_eq!(extract_filename(line), "src/main.rs");
    }

    #[test]
    fn is_ignored_file_should_detect_lockfiles() {
        assert!(is_ignored_file("package-lock.json"));
        assert!(is_ignored_file("yarn.lock"));
        assert!(is_ignored_file("Cargo.lock"));
        assert!(is_ignored_file("pnpm-lock.yaml"));
        assert!(is_ignored_file("go.sum"));
    }

    #[test]
    fn is_ignored_file_should_detect_minified_files() {
        assert!(is_ignored_file("app.min.js"));
        assert!(is_ignored_file("styles.min.css"));
    }

    #[test]
    fn is_ignored_file_should_allow_normal_files() {
        assert!(!is_ignored_file("src/main.rs"));
        assert!(!is_ignored_file("lib/index.ts"));
        assert!(!is_ignored_file("README.md"));
    }

    #[test]
    fn filter_diff_should_remove_lockfile_changes() {
        let diff = "\
diff --git a/src/main.rs b/src/main.rs
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,1 +1,2 @@
 fn main() {}
+// new line
diff --git a/package-lock.json b/package-lock.json
--- a/package-lock.json
+++ b/package-lock.json
@@ -1,1 +1,2 @@
-removed line
+added line";
        let filtered = filter_diff(diff);
        assert!(filtered.contains("src/main.rs"));
        assert!(!filtered.contains("package-lock.json"));
    }

    #[test]
    fn truncate_diff_should_keep_small_diffs_intact() {
        let small_diff = "a small diff under 10KB";
        assert_eq!(truncate_diff(small_diff), small_diff);
    }
}
