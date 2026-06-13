use std::path::{Path, PathBuf};

use colored::Colorize;
use dialoguer::{Input, Password, Select};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, ConfigError};

const CONFIG_FILE_NAME: &str = ".gitsumi.toml";
const ENV_PROVIDER_TYPE: &str = "GITSUMI_PROVIDER_TYPE";
const ENV_API_KEY: &str = "GITSUMI_API_KEY";
const ENV_MODEL: &str = "GITSUMI_MODEL";
const ENV_API_URL: &str = "GITSUMI_API_URL";
const ENV_LANGUAGE: &str = "GITSUMI_LANGUAGE";
const ENV_FORMAT: &str = "GITSUMI_FORMAT";

/// Application configuration, loaded from global/local TOML files and env vars.
#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct Config {
    /// LLM provider settings.
    #[serde(default)]
    pub provider: ProviderConfig,
    /// Commit message formatting preferences.
    #[serde(default)]
    pub commit: CommitConfig,
    /// Runtime behavior flags.
    #[serde(default)]
    pub behavior: BehaviorConfig,
}

/// LLM provider settings (API key, model, URL).
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ProviderConfig {
    /// Provider type (openai-compatible or anthropic).
    #[serde(default)]
    pub provider_type: ProviderType,
    /// Model identifier (e.g. `gpt-4o`, `claude-sonnet-4-20250514`).
    #[serde(default = "default_model")]
    pub model: String,
    /// API key for the provider.
    #[serde(default)]
    pub api_key: Option<String>,
    /// Base URL for the provider API.
    #[serde(default)]
    pub api_url: String,
}

/// Commit message formatting preferences.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct CommitConfig {
    /// Commit message style.
    #[serde(default = "default_format")]
    pub format: CommitFormat,
    /// Language code for the commit message.
    #[serde(default = "default_language")]
    pub language: String,
    /// Whether to include a commit body.
    #[serde(default = "default_body")]
    pub body: bool,
    /// Maximum length of the subject line.
    #[serde(default = "default_max_subject_length")]
    pub max_subject_length: usize,
}

/// Runtime behavior flags.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct BehaviorConfig {
    /// Skip interactive review and commit immediately.
    #[serde(default)]
    pub auto_commit: bool,
    /// Number of message variations to generate.
    #[serde(default = "default_generate_count")]
    pub generate_count: u8,
}

/// Supported commit message formats.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum CommitFormat {
    /// `type(scope): description` style.
    Conventional,
    /// Plain one-line message.
    Simple,
    /// `:emoji: description` style.
    Gitmoji,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            provider_type: ProviderType::default(),
            model: default_model(),
            api_key: None,
            api_url: String::new(),
        }
    }
}

impl Default for CommitConfig {
    fn default() -> Self {
        Self {
            format: default_format(),
            language: default_language(),
            body: default_body(),
            max_subject_length: default_max_subject_length(),
        }
    }
}

impl Default for BehaviorConfig {
    fn default() -> Self {
        Self {
            auto_commit: false,
            generate_count: default_generate_count(),
        }
    }
}

impl Default for CommitFormat {
    fn default() -> Self {
        Self::Conventional
    }
}

/// Supported LLM provider types.
#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
pub enum ProviderType {
    /// OpenAI-compatible API (`OpenAI`, `OpenRouter`, `Ollama`, `LiteLLM`, etc.).
    #[serde(rename = "openai-compatible")]
    OpenAiCompatible,
    /// Anthropic Messages API.
    #[serde(rename = "anthropic")]
    Anthropic,
}

impl Default for ProviderType {
    fn default() -> Self {
        Self::OpenAiCompatible
    }
}

impl ProviderType {
    /// Returns the default API URL for this provider type.
    #[must_use]
    pub fn default_api_url(&self) -> String {
        match self {
            ProviderType::OpenAiCompatible => "https://api.openai.com/v1".to_string(),
            ProviderType::Anthropic => "https://api.anthropic.com".to_string(),
        }
    }

    /// Returns the display label for this provider type.
    #[must_use]
    pub fn display_label(&self) -> &str {
        match self {
            ProviderType::OpenAiCompatible => "OpenAI-compatible",
            ProviderType::Anthropic => "Anthropic",
        }
    }
}

fn default_model() -> String {
    String::new()
}

fn default_format() -> CommitFormat {
    CommitFormat::Conventional
}

fn default_language() -> String {
    "en".to_string()
}

fn default_body() -> bool {
    true
}

fn default_max_subject_length() -> usize {
    72
}

fn default_generate_count() -> u8 {
    1
}

impl Config {
    /// Runs the interactive setup wizard to configure model, API key, and preferences.
    ///
    /// # Errors
    /// Returns [`AppError::Config`] if the model is empty or saving fails.
    #[expect(clippy::too_many_lines)]
    pub fn run_setup_wizard() -> Result<Self, AppError> {
        let existing = Config::load().unwrap_or_default();
        let has_existing = !existing.provider.model.is_empty()
            || existing
                .provider
                .api_key
                .as_ref()
                .is_some_and(|k| !k.is_empty());

        eprintln!();
        eprintln!("{}", "  Gitsumi - Setup Wizard".cyan().bold());
        eprintln!("{}", "  ──────────────────────────".cyan());
        eprintln!();

        if has_existing
            && let Some(path) = global_config_path()
            && path.exists()
        {
            eprintln!(
                "  {} {}",
                "Existing config found at".dimmed(),
                path.display().to_string().dimmed()
            );
            eprintln!("  {}", "Press Enter to keep current value.".dimmed());
            eprintln!();
        }

        let provider_labels = [
            "OpenAI-compatible (OpenAI, OpenRouter, Ollama, etc.)",
            "Anthropic",
        ];
        let current_provider_index = match existing.provider.provider_type {
            ProviderType::OpenAiCompatible => 0,
            ProviderType::Anthropic => 1,
        };

        let provider_index = Select::new()
            .with_prompt("  Provider type")
            .items(provider_labels)
            .default(current_provider_index)
            .interact()
            .map_err(|e| ConfigError::InputError(e.to_string()))?;

        let provider_type = match provider_index {
            1 => ProviderType::Anthropic,
            _ => ProviderType::OpenAiCompatible,
        };

        let models = match provider_type {
            ProviderType::OpenAiCompatible => vec![
                "gpt-4o",
                "gpt-4.1",
                "gpt-4.1-mini",
                "openai/o3",
                "deepseek/deepseek-chat-v3",
                "Other (enter manually)",
            ],
            ProviderType::Anthropic => vec![
                "claude-sonnet-4-20250514",
                "claude-haiku-4-20250514",
                "claude-3.5-sonnet-20241022",
                "Other (enter manually)",
            ],
        };

        eprintln!();
        eprintln!("  Popular models:");
        for m in &models {
            eprintln!("    {m}");
        }
        eprintln!();

        let model_default = if existing.provider.model.is_empty() {
            String::new()
        } else {
            existing.provider.model.clone()
        };

        let model: String = Input::new()
            .with_prompt("  Model")
            .default(model_default)
            .interact_text()
            .map_err(|e| ConfigError::InputError(e.to_string()))?;

        if model.trim().is_empty() {
            return Err(AppError::Config(ConfigError::InvalidValue {
                key: "model".to_string(),
                reason: "model cannot be empty".to_string(),
            }));
        }

        let default_url = provider_type.default_api_url();
        let api_url_default = if existing.provider.api_url.is_empty() {
            default_url
        } else {
            existing.provider.api_url.clone()
        };

        let api_url: String = Input::new()
            .with_prompt("  API URL")
            .default(api_url_default)
            .interact_text()
            .map_err(|e| ConfigError::InputError(e.to_string()))?;

        let provider_label = provider_type.display_label();
        let api_key = match existing.get_api_key() {
            Some(key) => {
                let masked = mask_api_key(key);
                let input: String = Input::new()
                    .with_prompt(format!("  {provider_label} API key [{masked}]"))
                    .default(String::new())
                    .interact_text()
                    .map_err(|e| ConfigError::InputError(e.to_string()))?;
                if input.trim().is_empty() {
                    key.to_string()
                } else {
                    input
                }
            }
            None => Password::new()
                .with_prompt(format!("  {provider_label} API key"))
                .interact()
                .map_err(|e| ConfigError::InputError(e.to_string()))?,
        };

        let formats = ["conventional", "simple", "gitmoji"];
        let current_format_index = match existing.commit.format {
            CommitFormat::Conventional => 0,
            CommitFormat::Simple => 1,
            CommitFormat::Gitmoji => 2,
        };

        let format_index = Select::new()
            .with_prompt("  Commit format")
            .items(formats)
            .default(current_format_index)
            .interact()
            .map_err(|e| ConfigError::InputError(e.to_string()))?;

        let format = match format_index {
            0 => CommitFormat::Conventional,
            1 => CommitFormat::Simple,
            _ => CommitFormat::Gitmoji,
        };

        let body_default = usize::from(!existing.commit.body);
        let include_body = Select::new()
            .with_prompt("  Include commit body?")
            .items(["Yes", "No"])
            .default(body_default)
            .interact()
            .map_err(|e| ConfigError::InputError(e.to_string()))?
            == 0;

        let language: String = Input::new()
            .with_prompt("  Language")
            .default(existing.commit.language)
            .interact_text()
            .map_err(|e| ConfigError::InputError(e.to_string()))?;

        let config = Config {
            provider: ProviderConfig {
                provider_type,
                model,
                api_key: Some(api_key),
                api_url,
            },
            commit: CommitConfig {
                format,
                language,
                body: include_body,
                max_subject_length: default_max_subject_length(),
            },
            behavior: BehaviorConfig {
                auto_commit: false,
                generate_count: default_generate_count(),
            },
        };

        config.save_global()?;
        eprintln!();
        eprintln!("{}", "  Config saved to ~/.gitsumi.toml".green().bold());
        eprintln!();

        Ok(config)
    }

    /// Loads configuration by merging global, local, and environment values.
    ///
    /// # Errors
    /// Returns [`AppError::Config`] if config files exist but cannot be parsed.
    pub fn load() -> Result<Self, AppError> {
        let mut config = Self::default();

        if let Some(global_path) = global_config_path()
            && global_path.exists()
        {
            config = Self::merge_from_file(&config, &global_path)?;
        }

        if let Some(local_path) = local_config_path()
            && local_path.exists()
        {
            config = Self::merge_from_file(&config, &local_path)?;
        }

        config.merge_env_vars();

        Ok(config)
    }

    /// Saves the configuration to a TOML file at the given path.
    ///
    /// # Errors
    /// Returns [`AppError::Config`] if serialization or file write fails.
    pub fn save(&self, path: &Path) -> Result<(), AppError> {
        let content =
            toml::to_string_pretty(self).map_err(|e| ConfigError::ParseError(e.to_string()))?;
        std::fs::write(path, content).map_err(|e| ConfigError::ParseError(e.to_string()))?;
        Ok(())
    }

    /// Saves the configuration to the global `~/.gitsumi.toml` file.
    ///
    /// # Errors
    /// Returns [`AppError::Config`] if the home directory is unavailable or saving fails.
    pub fn save_global(&self) -> Result<(), AppError> {
        let path =
            global_config_path().ok_or_else(|| ConfigError::FileNotFound(PathBuf::from("~")))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| ConfigError::ParseError(e.to_string()))?;
        }
        self.save(&path)
    }

    /// Returns the API key if set and non-empty.
    #[must_use]
    pub fn get_api_key(&self) -> Option<&str> {
        self.provider.api_key.as_deref().filter(|k| !k.is_empty())
    }

    /// Returns the effective API URL, falling back to the provider-type default.
    #[must_use]
    pub fn effective_api_url(&self) -> String {
        if self.provider.api_url.is_empty() {
            self.provider.provider_type.default_api_url()
        } else {
            self.provider.api_url.clone()
        }
    }

    fn merge_from_file(base: &Config, path: &Path) -> Result<Config, AppError> {
        let content = std::fs::read_to_string(path)
            .map_err(|_| ConfigError::FileNotFound(path.to_path_buf()))?;
        let file_config: Config =
            toml::from_str(&content).map_err(|e| ConfigError::ParseError(e.to_string()))?;
        Ok(Self::merge(base, &file_config))
    }

    fn merge(base: &Config, override_config: &Config) -> Config {
        let provider_type = if override_config.provider.provider_type == ProviderType::default()
            && base.provider.provider_type != ProviderType::default()
        {
            base.provider.provider_type
        } else {
            override_config.provider.provider_type
        };

        Config {
            provider: ProviderConfig {
                provider_type,
                model: if override_config.provider.model.is_empty() {
                    base.provider.model.clone()
                } else {
                    override_config.provider.model.clone()
                },
                api_key: override_config
                    .provider
                    .api_key
                    .clone()
                    .or_else(|| base.provider.api_key.clone()),
                api_url: if override_config.provider.api_url.is_empty() {
                    base.provider.api_url.clone()
                } else {
                    override_config.provider.api_url.clone()
                },
            },
            commit: CommitConfig {
                format: override_config.commit.format.clone(),
                language: if override_config.commit.language == default_language() {
                    base.commit.language.clone()
                } else {
                    override_config.commit.language.clone()
                },
                body: override_config.commit.body,
                max_subject_length: override_config.commit.max_subject_length,
            },
            behavior: BehaviorConfig {
                auto_commit: override_config.behavior.auto_commit,
                generate_count: override_config.behavior.generate_count,
            },
        }
    }

    fn merge_env_vars(&mut self) {
        if let Ok(val) = std::env::var(ENV_PROVIDER_TYPE) {
            self.provider.provider_type = match val.to_lowercase().as_str() {
                "openai-compatible" | "openai_compatible" => ProviderType::OpenAiCompatible,
                "anthropic" => ProviderType::Anthropic,
                _ => self.provider.provider_type,
            };
        }
        if let Ok(val) = std::env::var(ENV_API_KEY) {
            self.provider.api_key = Some(val);
        }
        if let Ok(val) = std::env::var(ENV_MODEL) {
            self.provider.model = val;
        }
        if let Ok(val) = std::env::var(ENV_API_URL) {
            self.provider.api_url = val;
        }
        if let Ok(val) = std::env::var(ENV_LANGUAGE) {
            self.commit.language = val;
        }
        if let Ok(val) = std::env::var(ENV_FORMAT) {
            self.commit.format = match val.to_lowercase().as_str() {
                "conventional" => CommitFormat::Conventional,
                "simple" => CommitFormat::Simple,
                "gitmoji" => CommitFormat::Gitmoji,
                _ => self.commit.format.clone(),
            };
        }
    }
}

fn global_config_path() -> Option<PathBuf> {
    dirs::home_dir().map(|p| p.join(CONFIG_FILE_NAME))
}

fn local_config_path() -> Option<PathBuf> {
    std::env::current_dir()
        .ok()
        .map(|p| p.join(CONFIG_FILE_NAME))
}

fn mask_api_key(key: &str) -> String {
    if key.len() <= 8 {
        "*".repeat(key.len())
    } else {
        let visible = &key[key.len() - 4..];
        format!("****{visible}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_should_have_expected_values() {
        let config = Config::default();
        assert!(config.provider.model.is_empty());
        assert!(config.provider.api_url.is_empty());
        assert_eq!(
            config.provider.provider_type,
            ProviderType::OpenAiCompatible
        );
        assert_eq!(config.commit.format, CommitFormat::Conventional);
        assert_eq!(config.commit.language, "en");
        assert!(config.commit.body);
        assert_eq!(config.commit.max_subject_length, 72);
        assert!(!config.behavior.auto_commit);
        assert_eq!(config.behavior.generate_count, 1);
    }

    #[test]
    fn get_api_key_should_return_none_when_empty() {
        let config = Config {
            provider: ProviderConfig {
                api_key: Some(String::new()),
                ..ProviderConfig::default()
            },
            ..Config::default()
        };
        assert!(config.get_api_key().is_none());
    }

    #[test]
    fn get_api_key_should_return_some_when_set() {
        let config = Config {
            provider: ProviderConfig {
                api_key: Some("sk-test-123".to_string()),
                ..ProviderConfig::default()
            },
            ..Config::default()
        };
        assert_eq!(config.get_api_key(), Some("sk-test-123"));
    }

    #[test]
    fn config_should_serialize_to_toml() {
        let config = Config::default();
        let toml_str = toml::to_string(&config).expect("should serialize");
        assert!(toml_str.contains("openai-compatible"));
        assert!(toml_str.contains("conventional"));
    }

    #[test]
    fn config_should_deserialize_from_toml() {
        let toml_str = r#"
[provider]
provider_type = "anthropic"
model = "claude-sonnet-4-20250514"
api_key = "sk-ant-test"

[commit]
format = "simple"
language = "ja"
body = false

[behavior]
auto_commit = true
"#;
        let config: Config = toml::from_str(toml_str).expect("should deserialize");
        assert_eq!(config.provider.provider_type, ProviderType::Anthropic);
        assert_eq!(config.provider.model, "claude-sonnet-4-20250514");
        assert_eq!(config.commit.format, CommitFormat::Simple);
        assert_eq!(config.commit.language, "ja");
        assert!(!config.commit.body);
        assert!(config.behavior.auto_commit);
    }

    #[test]
    fn merge_should_prefer_override_values() {
        let base = Config::default();
        let override_config = Config {
            provider: ProviderConfig {
                provider_type: ProviderType::Anthropic,
                model: "claude-sonnet-4-20250514".to_string(),
                api_key: Some("sk-ant-override".to_string()),
                api_url: String::new(),
            },
            ..Config::default()
        };
        let merged = Config::merge(&base, &override_config);
        assert_eq!(merged.provider.provider_type, ProviderType::Anthropic);
        assert_eq!(merged.provider.model, "claude-sonnet-4-20250514");
        assert_eq!(merged.provider.api_key, Some("sk-ant-override".to_string()));
    }

    #[test]
    fn save_and_load_should_roundtrip() {
        let dir = std::env::temp_dir().join("gitsumi_test");
        std::fs::create_dir_all(&dir).ok();
        let path = dir.join("test_config.toml");

        let original = Config {
            provider: ProviderConfig {
                provider_type: ProviderType::Anthropic,
                model: "test-model".to_string(),
                api_key: Some("sk-test".to_string()),
                api_url: "https://api.anthropic.com".to_string(),
            },
            commit: CommitConfig {
                format: CommitFormat::Gitmoji,
                language: "de".to_string(),
                body: false,
                max_subject_length: 50,
            },
            behavior: BehaviorConfig {
                auto_commit: true,
                generate_count: 3,
            },
        };

        original.save(&path).expect("should save");
        let loaded = Config::merge_from_file(&Config::default(), &path).expect("should load");

        assert_eq!(loaded.provider.provider_type, ProviderType::Anthropic);
        assert_eq!(loaded.provider.model, "test-model");
        assert_eq!(loaded.provider.api_key, Some("sk-test".to_string()));
        assert_eq!(loaded.commit.format, CommitFormat::Gitmoji);
        assert_eq!(loaded.commit.language, "de");
        assert!(!loaded.commit.body);
        assert_eq!(loaded.commit.max_subject_length, 50);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn effective_api_url_should_return_default_when_empty() {
        let config = Config::default();
        assert_eq!(
            config.effective_api_url(),
            "https://api.openai.com/v1"
        );
    }

    #[test]
    fn effective_api_url_should_return_custom_when_set() {
        let config = Config {
            provider: ProviderConfig {
                api_url: "https://openrouter.ai/api/v1".to_string(),
                ..ProviderConfig::default()
            },
            ..Config::default()
        };
        assert_eq!(config.effective_api_url(), "https://openrouter.ai/api/v1");
    }

    #[test]
    fn effective_api_url_should_return_anthropic_default() {
        let config = Config {
            provider: ProviderConfig {
                provider_type: ProviderType::Anthropic,
                ..ProviderConfig::default()
            },
            ..Config::default()
        };
        assert_eq!(config.effective_api_url(), "https://api.anthropic.com");
    }

    #[test]
    fn provider_type_default_urls() {
        assert_eq!(
            ProviderType::OpenAiCompatible.default_api_url(),
            "https://api.openai.com/v1"
        );
        assert_eq!(
            ProviderType::Anthropic.default_api_url(),
            "https://api.anthropic.com"
        );
    }

    #[test]
    fn mask_api_key_should_hide_most_characters() {
        assert_eq!(mask_api_key("sk-abc-1234-5678"), "****5678");
    }

    #[test]
    fn mask_api_key_should_handle_short_keys() {
        assert_eq!(mask_api_key("short"), "*****");
    }

    #[test]
    fn mask_api_key_should_handle_eight_char_keys() {
        assert_eq!(mask_api_key("12345678"), "********");
    }
}
