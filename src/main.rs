pub const VERSION: &str = env!("CARGO_PKG_VERSION");

use clap::Parser;
use colored::Colorize;

use gitsumi::cli::{Cli, Commands, ConfigAction};
use gitsumi::commit::{
    ReviewAction, commit_parsed, edit_in_editor, execute_commit, format_commit_message,
    interactive_review, parse_commit_message,
};
use gitsumi::config::Config;
use gitsumi::error::ProviderError;
use gitsumi::git::{filter_diff, get_all_diff, get_staged_diff, stage_all, truncate_diff};
use gitsumi::prompt::build_messages;
use gitsumi::providers::{GenerateRequest, create_provider};
use gitsumi::streaming::{display_stream, print_banner, print_commit_message};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    colored::control::set_override(true);

    let cli = Cli::parse();

    let result = match cli.command {
        Some(Commands::Config { action }) => {
            let config = Config::load().unwrap_or_default();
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
    let msg = err.to_string();
    if msg.contains("No staged changes") {
        eprintln!("{} {}", "error:".red().bold(), msg.yellow());
    } else if msg.contains("API key not found") {
        eprintln!("{} {}", "error:".red().bold(), msg.yellow());
        eprintln!(
            "       Run {} to set up your API key.",
            "gitsumi config setup".cyan()
        );
    } else if msg.contains("No model configured") {
        eprintln!("{} {}", "error:".red().bold(), msg.yellow());
        eprintln!(
            "       Run {} to set your model.",
            "gitsumi config setup".cyan()
        );
    } else if msg.contains("Not a git repository") {
        eprintln!("{} {}", "error:".red().bold(), msg.yellow());
    } else if msg.contains("Rate limited") {
        eprintln!("{} {}", "error:".red().bold(), msg.yellow());
        eprintln!("       Wait a moment and try again.");
    } else {
        eprintln!("{} {}", "error:".red().bold(), msg);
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

    let raw_diff = if cli.all {
        let diff = get_all_diff()?;
        stage_all()?;
        eprintln!("  {}", "Staged all changes.".cyan());
        diff
    } else {
        get_staged_diff()?
    };

    let filtered = filter_diff(&raw_diff);
    let diff = truncate_diff(&filtered);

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
        max_tokens: 1024,
        temperature: 0.7,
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
