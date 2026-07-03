pub const VERSION: &str = env!("CARGO_PKG_VERSION");

use clap::Parser;
use colored::Colorize;
use std::io::IsTerminal;

use gitsumi::cli::{Cli, ColorWhen, Commands, ConfigAction};
use gitsumi::commit::{
    ReviewAction, commit_parsed, edit_in_editor, execute_commit, format_commit_message,
    interactive_review, parse_commit_message,
};
use gitsumi::config::Config;
use gitsumi::error::{GitError, ProviderError};
use gitsumi::git::{filter_diff, get_staged_diff, stage_all, summarize_oversized};
use gitsumi::prompt::build_messages;
use gitsumi::providers::{GenerateRequest, create_provider};
use gitsumi::streaming::{display_stream, print_banner, print_commit_message};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    let use_color = match cli.color {
        ColorWhen::Always => true,
        ColorWhen::Never => false,
        ColorWhen::Auto => std::io::stderr().is_terminal(),
    };
    colored::control::set_override(use_color);

    let result = match cli.command {
        Some(Commands::Config { action }) => {
            // Surface config parse errors instead of silently falling back to
            // defaults, so the user knows their config file is broken.
            let config = match Config::load() {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("{} {e}", "warning:".yellow().bold());
                    eprintln!(
                        "       Falling back to defaults. Run {} to fix.",
                        "gitsumi config setup".cyan()
                    );
                    eprintln!();
                    Config::default()
                }
            };
            handle_config(action.as_ref(), &config)
        }
        None => {
            let config = Config::load()?;
            handle_commit(&cli, &config).await
        }
    };

    if let Err(e) = result {
        eprint_error(&e);
        std::process::exit(1);
    }

    Ok(())
}

fn eprint_error(err: &anyhow::Error) {
    // Dispatch on the typed source error rather than substring-matching the
    // human-readable message, so hint changes stay in lockstep with the error
    // variants.
    if let Some(GitError::NoStagedChanges) = err.downcast_ref::<GitError>() {
        eprintln!("{} {err}", "error:".red().bold());
    } else if let Some(GitError::NotGitRepo) = err.downcast_ref::<GitError>() {
        eprintln!("{} {err}", "error:".red().bold());
    } else if let Some(ProviderError::MissingApiKey) = err.downcast_ref::<ProviderError>() {
        eprintln!("{} {err}", "error:".red().bold());
        eprintln!(
            "       Run {} to set up your API key.",
            "gitsumi config setup".cyan()
        );
    } else if let Some(ProviderError::MissingModel) = err.downcast_ref::<ProviderError>() {
        eprintln!("{} {err}", "error:".red().bold());
        eprintln!(
            "       Run {} to set your model.",
            "gitsumi config setup".cyan()
        );
    } else if let Some(ProviderError::RateLimited) = err.downcast_ref::<ProviderError>() {
        eprintln!("{} {err}", "error:".red().bold());
        eprintln!("       Wait a moment and try again.");
    } else {
        eprintln!("{} {err}", "error:".red().bold());
    }
}

fn handle_config(action: Option<&ConfigAction>, config: &Config) -> anyhow::Result<()> {
    match action {
        Some(ConfigAction::Setup) => {
            Config::run_setup_wizard()?;
        }
        Some(ConfigAction::Show) | None => {
            let content = toml::to_string_pretty(config)
                .unwrap_or_else(|_| "Failed to serialize config".to_string());
            println!("{content}");
        }
    }
    Ok(())
}

async fn handle_commit(cli: &Cli, config: &Config) -> anyhow::Result<()> {
    print_banner();

    if cli.all {
        stage_all()?;
        eprintln!("  {}", "Staged all changes.".cyan());
    }

    let raw_diff = get_staged_diff()?;

    let filtered = filter_diff(&raw_diff);
    let diff = summarize_oversized(&filtered);

    let api_key = config.get_api_key().ok_or(ProviderError::MissingApiKey)?;

    let model = cli.model.as_deref().unwrap_or(&config.provider.model);
    if model.is_empty() {
        return Err(ProviderError::MissingModel.into());
    }
    let provider = create_provider(
        &config.provider.provider_type,
        api_key,
        &config.effective_api_url(),
    );
    eprintln!(
        "  {} {} via {}",
        "Model:".dimmed(),
        model.cyan(),
        provider.name().dimmed()
    );
    eprintln!();

    let (system_prompt, user_prompt) = build_messages(&diff, cli.context.as_deref(), config);

    let request = GenerateRequest {
        system_prompt,
        user_prompt,
        model: model.to_string(),
        max_tokens: config.provider.max_tokens,
        temperature: config.provider.temperature,
    };

    let raw_response = if cli.no_stream {
        eprintln!("  {} ", "Generating commit...".cyan().bold());
        eprintln!();
        provider.generate(&request).await?
    } else {
        let stream = provider.generate_stream(&request).await?;
        display_stream(stream).await?
    };

    let parsed = parse_commit_message(&raw_response);
    let message = format_commit_message(&parsed);

    print_commit_message(&message);

    if cli.dry_run {
        eprintln!("{}", "  Dry run - not committing.".yellow());
        return Ok(());
    }

    if cli.yes || config.behavior.auto_commit {
        commit_parsed(&parsed)?;
        eprintln!("{}", "  Committed!".green().bold());
        return Ok(());
    }

    if cli.edit {
        if let Some(edited) = edit_in_editor(&message) {
            execute_commit(&edited)?;
            eprintln!("{}", "  Committed!".green().bold());
        } else {
            eprintln!("{}", "  Aborted.".yellow());
        }
        return Ok(());
    }

    loop {
        match interactive_review(&message) {
            ReviewAction::Accept => {
                commit_parsed(&parsed)?;
                eprintln!("{}", "  Committed!".green().bold());
                break;
            }
            ReviewAction::Edit(edited) => {
                execute_commit(&edited)?;
                eprintln!("{}", "  Committed!".green().bold());
                break;
            }
            ReviewAction::Regenerate => {
                eprintln!();
                let raw_response = if cli.no_stream {
                    eprintln!("  {} ", "Generating commit...".cyan().bold());
                    eprintln!();
                    provider.generate(&request).await?
                } else {
                    let stream = provider.generate_stream(&request).await?;
                    display_stream(stream).await?
                };
                let parsed = parse_commit_message(&raw_response);
                let message = format_commit_message(&parsed);
                print_commit_message(&message);
            }
            ReviewAction::Abort => {
                eprintln!("{}", "  Aborted.".yellow());
                break;
            }
        }
    }

    Ok(())
}
