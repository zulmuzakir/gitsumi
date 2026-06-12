use crate::config::{CommitFormat, Config};

/// Builds the system prompt for commit message generation.
#[must_use]
pub fn build_system_prompt(config: &Config) -> String {
    let format_instruction = match config.commit.format {
        CommitFormat::Conventional => {
            "conventional commits format (type(scope): description). \
             Use types: feat, fix, refactor, docs, style, test, chore, perf, ci, build, revert. \
             Only include a scope if it's clearly relevant."
        }
        CommitFormat::Simple => {
            "a simple one-line commit message without any prefix or special formatting"
        }
        CommitFormat::Gitmoji => {
            "gitmoji format (:emoji: description). \
             Pick the most appropriate emoji for the change type."
        }
    };

    let body_instruction = if config.commit.body {
        "Include a detailed body explaining what changed and why, \
         separated from the subject by a blank line."
    } else {
        "Do NOT include a body. Subject line only."
    };

    format!(
        "You are an expert at writing git commit messages. \
         Generate a commit message based on the provided diff. \
         Follow these rules strictly:\n\
         - Use {format_instruction}\n\
         - Subject line must be max {max_len} characters\n\
         - Use imperative mood (\"add\" not \"added\" or \"adds\")\n\
         - Do not start the subject with a capital letter after the type prefix\n\
         - {body_instruction}\n\
         - Language: {language}\n\
         - Do not include any preamble, explanation, or markdown formatting\n\
         - Output ONLY the raw commit message text, nothing else",
        max_len = config.commit.max_subject_length,
        language = config.commit.language,
    )
}

/// Builds the user prompt containing the diff and optional context.
#[must_use]
pub fn build_user_prompt(diff: &str, context: Option<&str>) -> String {
    let mut prompt = String::from("Generate a commit message for these changes:\n\n");

    if let Some(ctx) = context {
        prompt.push_str("Additional context: ");
        prompt.push_str(ctx);
        prompt.push_str("\n\n");
    }

    prompt.push_str("Diff:\n");
    prompt.push_str(diff);

    prompt
}

/// Builds both system and user prompts.
#[must_use]
pub fn build_messages(diff: &str, context: Option<&str>, config: &Config) -> (String, String) {
    let system = build_system_prompt(config);
    let user = build_user_prompt(diff, context);
    (system, user)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> Config {
        Config::default()
    }

    #[test]
    fn system_prompt_should_contain_conventional_format_by_default() {
        let config = test_config();
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("conventional commits"));
    }

    #[test]
    fn system_prompt_should_contain_simple_format() {
        let mut config = test_config();
        config.commit.format = CommitFormat::Simple;
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("simple one-line"));
    }

    #[test]
    fn system_prompt_should_contain_gitmoji_format() {
        let mut config = test_config();
        config.commit.format = CommitFormat::Gitmoji;
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("gitmoji"));
    }

    #[test]
    fn system_prompt_should_include_body_instruction() {
        let config = test_config();
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("detailed body"));
    }

    #[test]
    fn system_prompt_should_include_no_body_instruction_when_disabled() {
        let mut config = test_config();
        config.commit.body = false;
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("Do NOT include a body"));
    }

    #[test]
    fn user_prompt_should_include_diff() {
        let prompt = build_user_prompt("added new file", None);
        assert!(prompt.contains("added new file"));
        assert!(prompt.contains("Diff:"));
    }

    #[test]
    fn user_prompt_should_include_context() {
        let prompt = build_user_prompt("diff content", Some("this fixes a bug"));
        assert!(prompt.contains("this fixes a bug"));
        assert!(prompt.contains("Additional context"));
    }

    #[test]
    fn build_messages_should_return_both_prompts() {
        let config = test_config();
        let (system, user) = build_messages("diff", None, &config);
        assert!(!system.is_empty());
        assert!(!user.is_empty());
        assert!(user.contains("diff"));
    }
}
