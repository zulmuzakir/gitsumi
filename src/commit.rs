use std::process::Command;

use colored::Colorize;
use dialoguer::{Input, Select};

use crate::error::GitError;

pub struct ParsedCommit {
    pub subject: String,
    pub body: Option<String>,
}

pub fn parse_commit_message(raw: &str) -> ParsedCommit {
    let cleaned = clean_raw_response(raw);
    let lines: Vec<&str> = cleaned.lines().collect();

    let subject = lines.first().unwrap_or(&"").to_string();

    let body = if lines.len() > 1 {
        let body_lines: Vec<&str> = lines[1..]
            .iter()
            .skip_while(|l| l.trim().is_empty())
            .cloned()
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
        .map(|l| l.trim_end())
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

pub fn format_commit_message(parsed: &ParsedCommit) -> String {
    match &parsed.body {
        Some(body) => format!("{}\n\n{}", parsed.subject, body),
        None => parsed.subject.clone(),
    }
}

pub fn commit_parsed(parsed: &ParsedCommit) -> Result<(), GitError> {
    match &parsed.body {
        Some(body) => execute_commit_with_body(&parsed.subject, body),
        None => execute_commit(&parsed.subject),
    }
}

pub enum ReviewAction {
    Accept,
    Edit(String),
    Regenerate,
    Abort,
}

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

pub fn edit_in_editor(message: &str) -> Option<String> {
    let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vim".to_string());

    let mut temp_file = std::env::temp_dir();
    temp_file.push("commitbrew-edit.msg");
    std::fs::write(&temp_file, message).ok()?;

    let status = Command::new(&editor)
        .arg(&temp_file)
        .status()
        .ok()?;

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
    fn parse_simple_subject() {
        let parsed = parse_commit_message("feat: add login page");
        assert_eq!(parsed.subject, "feat: add login page");
        assert_eq!(parsed.body, None);
    }

    #[test]
    fn parse_subject_and_body() {
        let parsed = parse_commit_message("feat: add login page\n\nAdd the login form\nwith validation");
        assert_eq!(parsed.subject, "feat: add login page");
        assert_eq!(parsed.body, Some("Add the login form\nwith validation".to_string()));
    }

    #[test]
    fn clean_markdown_code_block() {
        let raw = "```feat: add login page```";
        let parsed = parse_commit_message(raw);
        assert_eq!(parsed.subject, "feat: add login page");
    }

    #[test]
    fn clean_markdown_code_block_with_language() {
        let raw = "```text\nfeat: add login page\n```";
        let parsed = parse_commit_message(raw);
        assert_eq!(parsed.subject, "feat: add login page");
    }

    #[test]
    fn format_commit_with_body() {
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
    fn format_commit_without_body() {
        let parsed = ParsedCommit {
            subject: "chore: update deps".to_string(),
            body: None,
        };
        assert_eq!(format_commit_message(&parsed), "chore: update deps");
    }
}
