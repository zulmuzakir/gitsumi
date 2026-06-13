//! Gitsumi — AI-powered git commit message generator.
//!
//! Analyzes your staged git diff and generates conventional commit messages
//! using LLM providers (OpenAI-compatible and Anthropic APIs).

#![deny(missing_docs)]

/// Command-line interface definitions.
pub mod cli;
/// Commit message parsing, formatting, and execution.
pub mod commit;
/// Configuration loading, merging, and persistence.
pub mod config;
/// Application error types.
pub mod error;
/// Git operations (diff, stage, commit).
pub mod git;
/// LLM prompt construction.
pub mod prompt;
/// LLM provider implementations.
pub mod providers;
/// Streaming output display utilities.
pub mod streaming;
