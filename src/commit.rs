use std::process::Command;

use colored::Colorize;
use dialoguer::{Input, Select};

use crate::error::GitError;

/// A parsed commit message with optional body.
pub struct ParsedCommit {
    /// The subject line of the commit.
    pub subject: String,
    /// Optional multi-line body.
    pub body: Option<String>,
}

/// Parses a raw LLM response into a structured commit message.
///
/// Strips markdown code fences and splits into subject + body.
#[must_use]
pub fn parse_commit_message(raw: &str) -> ParsedCommit {
    let cleaned = clean_raw_response(raw);
    let lines: Vec<&str> = cleaned.lines().collect();

    let subject = (*lines.first().unwrap_or(&"")).to_string();

    let body = if lines.len() > 1 {
        let body_lines: Vec<&str> = lines[1..]
            .iter()
            .skip_while(|l| l.trim().is_empty())
            .copied()
            .collect();
        let body_text = body_lines.join("\n").trim_end().to_string();
        if body_text.is_empty() {
            None
        } else {
            Some(body_text)
        }
    } else {
        None
    };

    ParsedCommit { subject, body }
}

fn clean_raw_response(raw: &str) -> String {
    let trimmed = raw.trim();

    let cleaned = trimmed
        .lines()
        .map(str::trim_end)
        .collect::<Vec<&str>>()
        .join("\n");

    if let Some(stripped) = cleaned.strip_prefix("```") {
        let (lang_tag, rest) = if let Some(pos) = stripped.find('\n') {
            (&stripped[..pos], &stripped[pos..])
        } else {
            ("", stripped)
        };

        if lang_tag.chars().all(|c| c.is_alphanumeric() || c == '-') {
            let result = rest.trim_start_matches('\n');
            if let Some(stripped_end) = result.strip_suffix("```") {
                return stripped_end.trim().to_string();
            }
            return result.trim().to_string();
        }
    }

    cleaned
}

/// Executes `git commit -m` with the given message.
///
/// # Errors
/// Returns [`GitError::ExecutionFailed`] if git fails.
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

/// Executes `git commit -m` with subject and body separated by a blank line.
///
/// # Errors
/// Returns [`GitError::ExecutionFailed`] if git fails.
pub fn execute_commit_with_body(subject: &str, body: &str) -> Result<(), GitError> {
    let full_message = format!("{subject}\n\n{body}");
    execute_commit(&full_message)
}

/// Formats a [`ParsedCommit`] into a full commit message string.
#[must_use]
pub fn format_commit_message(parsed: &ParsedCommit) -> String {
    match &parsed.body {
        Some(body) => format!("{}\n\n{}", parsed.subject, body),
        None => parsed.subject.clone(),
    }
}

/// Commits a [`ParsedCommit`], using body if present.
///
/// # Errors
/// Returns [`GitError::ExecutionFailed`] if git fails.
pub fn commit_parsed(parsed: &ParsedCommit) -> Result<(), GitError> {
    match &parsed.body {
        Some(body) => execute_commit_with_body(&parsed.subject, body),
        None => execute_commit(&parsed.subject),
    }
}

/// User's choice during interactive commit review.
pub enum ReviewAction {
    /// Commit the message as-is.
    Accept,
    /// Commit with a user-edited message.
    Edit(String),
    /// Request a new generated message.
    Regenerate,
    /// Cancel the commit.
    Abort,
}

/// Presents an interactive menu to accept, edit, regenerate, or abort.
///
/// Falls back to "Abort" if the terminal is unavailable.
#[must_use]
pub fn interactive_review(message: &str) -> ReviewAction {
    let options = &["Accept", "Edit", "Regenerate", "Abort"];

    eprintln!();
    eprintln!("{}", "  Review the generated commit message:".bold());
    eprintln!();

    let selection = Select::new()
        .with_prompt("  Choose an action")
        .items(options)
        .default(0)
        .interact()
        .unwrap_or(3);

    match selection {
        0 => ReviewAction::Accept,
        1 => {
            let edited: String = Input::new()
                .with_prompt("  Commit message")
                .default(message.to_string())
                .interact_text()
                .unwrap_or_else(|_| message.to_string());
            ReviewAction::Edit(edited)
        }
        2 => ReviewAction::Regenerate,
        _ => ReviewAction::Abort,
    }
}

/// Opens the commit message in `$EDITOR` (defaults to vim) for manual editing.
///
/// Returns `None` if the editor exits unsuccessfully or the result is empty.
#[must_use]
pub fn edit_in_editor(message: &str) -> Option<String> {
    let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vim".to_string());

    let mut temp_file = std::env::temp_dir();
    temp_file.push("gitsumi-edit.msg");
    std::fs::write(&temp_file, message).ok()?;

    let status = Command::new(&editor).arg(&temp_file).status().ok()?;

    if !status.success() {
        return None;
    }

    let edited = std::fs::read_to_string(&temp_file).ok()?;
    let _ = std::fs::remove_file(&temp_file);

    let trimmed = edited.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_commit_should_extract_subject_from_single_line() {
        let parsed = parse_commit_message("feat: add login page");
        assert_eq!(parsed.subject, "feat: add login page");
        assert_eq!(parsed.body, None);
    }

    #[test]
    fn parse_commit_should_extract_subject_and_body() {
        let parsed =
            parse_commit_message("feat: add login page\n\nAdd the login form\nwith validation");
        assert_eq!(parsed.subject, "feat: add login page");
        assert_eq!(
            parsed.body,
            Some("Add the login form\nwith validation".to_string())
        );
    }

    #[test]
    fn parse_commit_should_strip_inline_code_fences() {
        let raw = "```feat: add login page```";
        let parsed = parse_commit_message(raw);
        assert_eq!(parsed.subject, "feat: add login page");
    }

    #[test]
    fn parse_commit_should_strip_code_fence_with_language_tag() {
        let raw = "```text\nfeat: add login page\n```";
        let parsed = parse_commit_message(raw);
        assert_eq!(parsed.subject, "feat: add login page");
    }

    #[test]
    fn format_commit_should_join_subject_and_body() {
        let parsed = ParsedCommit {
            subject: "fix: resolve crash".to_string(),
            body: Some("The crash was caused by...".to_string()),
        };
        assert_eq!(
            format_commit_message(&parsed),
            "fix: resolve crash\n\nThe crash was caused by..."
        );
    }

    #[test]
    fn format_commit_should_return_subject_when_no_body() {
        let parsed = ParsedCommit {
            subject: "chore: update deps".to_string(),
            body: None,
        };
        assert_eq!(format_commit_message(&parsed), "chore: update deps");
    }
}
