use std::path::PathBuf;

/// Top-level application error, wrapping all sub-error types.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// A git operation failed.
    #[error("{0}")]
    Git(#[from] GitError),
    /// An LLM provider operation failed.
    #[error("{0}")]
    Provider(#[from] ProviderError),
    /// A configuration error occurred.
    #[error("{0}")]
    Config(#[from] ConfigError),
}

/// Errors related to git operations.
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    /// No staged changes in the index.
    #[error("No staged changes found. Use `git add` or `gitsumi -a`")]
    NoStagedChanges,
    /// Git command execution failed.
    #[error("Failed to execute git: {0}")]
    ExecutionFailed(String),
    /// Not inside a git working tree.
    #[error("Not a git repository")]
    NotGitRepo,
    /// The diff was empty after filtering.
    #[error("Empty diff - nothing to commit")]
    EmptyDiff,
}

/// Errors related to LLM provider communication.
#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    /// API key is not configured.
    #[error("API key not found. Set GITSUMI_API_KEY or run `gitsumi config setup`")]
    MissingApiKey,
    /// HTTP request to the provider failed.
    #[error("Request failed: {0}")]
    RequestFailed(String),
    /// Error during streaming response.
    #[error("Streaming error: {0}")]
    StreamingError(String),
    /// Provider returned HTTP 429.
    #[error("Rate limited by provider. Try again in a moment.")]
    RateLimited,
    /// No model was configured.
    #[error("No model configured. Run `gitsumi config setup` to set your model and API key")]
    MissingModel,
    /// The requested model was not found.
    #[error("Model not found: {0}")]
    ModelNotFound(String),
}

/// Errors related to configuration loading and parsing.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// Config file does not exist at the expected path.
    #[error("Config file not found: {0}")]
    FileNotFound(PathBuf),
    /// Failed to parse config content.
    #[error("Failed to parse config: {0}")]
    ParseError(String),
    /// A config value is invalid.
    #[error("Invalid value for '{key}': {reason}")]
    InvalidValue {
        /// The configuration key that is invalid.
        key: String,
        /// Explanation of why the value is invalid.
        reason: String,
    },
    /// Terminal input error.
    #[error("Input error: {0}")]
    InputError(String),
}
