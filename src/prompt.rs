use crate::config::{CommitFormat, Config};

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

pub fn build_messages(diff: &str, context: Option<&str>, config: &Config) -> (String, String) {
    let system = build_system_prompt(config);
    let user = build_user_prompt(diff, context);
    (system, user)
}
