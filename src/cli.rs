use clap::{Parser, Subcommand};

/// Command-line interface definition for gitsumi.
#[derive(Parser)]
#[command(name = "gitsumi")]
#[command(bin_name = "gitsumi")]
#[command(version, about = "AI-powered git commit message generator")]
#[expect(clippy::struct_excessive_bools)]
pub struct Cli {
    /// Subcommand to run (e.g. `config`).
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Auto-commit without review
    #[arg(short, long)]
    pub yes: bool,

    /// Stage all changes before generating
    #[arg(short, long)]
    pub all: bool,

    /// Preview message without committing
    #[arg(short, long)]
    pub dry_run: bool,

    /// Open in $EDITOR before committing
    #[arg(short, long)]
    pub edit: bool,

    /// Add extra context to the prompt
    #[arg(short, long)]
    pub context: Option<String>,

    /// Number of message variations to generate
    #[arg(short, long, default_value_t = 1)]
    pub generate: u8,

    /// Override model for this run
    #[arg(short, long)]
    pub model: Option<String>,

    /// Disable streaming, wait for full response
    #[arg(long)]
    pub no_stream: bool,
}

/// Top-level subcommands for gitsumi.
#[derive(Subcommand)]
pub enum Commands {
    /// Interactive config setup
    Config {
        /// Config subcommand action.
        #[command(subcommand)]
        action: Option<ConfigAction>,
    },
}

/// Configuration subcommands.
#[derive(Subcommand)]
pub enum ConfigAction {
    /// Display current configuration
    Show,
    /// Interactive setup wizard
    Setup,
}
