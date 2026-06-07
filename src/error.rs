use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum CommitBrewError {
    #[error("{0}")]
    Git(#[from] GitError),
    #[error("{0}")]
    Provider(#[from] ProviderError),
    #[error("{0}")]
    Config(#[from] ConfigError),
}

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("No staged changes found. Use `git add` or `cbrew -a`")]
    NoStagedChanges,
    #[error("Failed to execute git: {0}")]
    ExecutionFailed(String),
    #[error("Not a git repository")]
    NotGitRepo,
    #[error("Empty diff - nothing to commit")]
    EmptyDiff,
}

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("API key not found. Set COMMITBREW_API_KEY or run `cbrew config setup`")]
    MissingApiKey,
    #[error("Request failed: {0}")]
    RequestFailed(String),
    #[error("Streaming error: {0}")]
    StreamingError(String),
    #[error("Rate limited by provider. Try again in a moment.")]
    RateLimited,
    #[error("No model configured. Run `cbrew config setup` to set your model and API key")]
    MissingModel,
    #[error("Model not found: {0}")]
    ModelNotFound(String),
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Config file not found: {0}")]
    FileNotFound(PathBuf),
    #[error("Failed to parse config: {0}")]
    ParseError(String),
    #[error("Invalid value for '{key}': {reason}")]
    InvalidValue { key: String, reason: String },
}
