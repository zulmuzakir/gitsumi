use clap::{Parser, Subcommand, ValueEnum};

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

    /// Override model for this run
    #[arg(short, long)]
    pub model: Option<String>,

    /// Disable streaming, wait for full response
    #[arg(long)]
    pub no_stream: bool,

    /// When to use color in output.
    #[arg(long, value_enum, default_value_t = ColorWhen::Auto)]
    pub color: ColorWhen,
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

/// When to emit colored output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorWhen {
    /// Always emit color codes, even when piped.
    Always,
    /// Emit color only when writing to a terminal.
    Auto,
    /// Never emit color codes.
    Never,
}
