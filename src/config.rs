use std::path::PathBuf;

use colored::Colorize;
use dialoguer::{Input, Password, Select};
use serde::{Deserialize, Serialize};

use crate::error::{CommitBrewError, ConfigError};

const CONFIG_FILE_NAME: &str = ".commitbrew.toml";
const ENV_API_KEY: &str = "COMMITBREW_API_KEY";
const ENV_MODEL: &str = "COMMITBREW_MODEL";
const ENV_API_URL: &str = "COMMITBREW_API_URL";
const ENV_LANGUAGE: &str = "COMMITBREW_LANGUAGE";
const ENV_FORMAT: &str = "COMMITBREW_FORMAT";

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Config {
    #[serde(default)]
    pub provider: ProviderConfig,
    #[serde(default)]
    pub commit: CommitConfig,
    #[serde(default)]
    pub behavior: BehaviorConfig,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ProviderConfig {
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default = "default_api_url")]
    pub api_url: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct CommitConfig {
    #[serde(default = "default_format")]
    pub format: CommitFormat,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_body")]
    pub body: bool,
    #[serde(default = "default_max_subject_length")]
    pub max_subject_length: usize,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct BehaviorConfig {
    #[serde(default)]
    pub auto_commit: bool,
    #[serde(default = "default_generate_count")]
    pub generate_count: u8,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum CommitFormat {
    Conventional,
    Simple,
    Gitmoji,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            provider: ProviderConfig::default(),
            commit: CommitConfig::default(),
            behavior: BehaviorConfig::default(),
        }
    }
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            model: default_model(),
            api_key: None,
            api_url: default_api_url(),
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

fn default_model() -> String {
    String::new()
}

fn default_api_url() -> String {
    "https://openrouter.ai/api/v1".to_string()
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
    pub fn run_setup_wizard() -> Result<Self, CommitBrewError> {
        let existing = Config::load().unwrap_or_default();
        let has_existing = !existing.provider.model.is_empty()
            || existing.provider.api_key.as_ref().is_some_and(|k| !k.is_empty());

        eprintln!();
        eprintln!("{}", "  Commit Brew - Setup Wizard".cyan().bold());
        eprintln!("{}", "  ──────────────────────────".cyan());
        eprintln!();

        if has_existing {
            if let Some(path) = global_config_path() {
                if path.exists() {
                    eprintln!(
                        "  {} {}",
                        "Existing config found at".dimmed(),
                        path.display().to_string().dimmed()
                    );
                    eprintln!("  {}", "Press Enter to keep current value.".dimmed());
                    eprintln!();
                }
            }
        }

        eprintln!("  Popular models:");
        eprintln!("    anthropic/claude-sonnet-4");
        eprintln!("    openai/gpt-4o");
        eprintln!("    google/gemini-2.5-flash");
        eprintln!("    deepseek/deepseek-chat-v3");
        eprintln!("    meta-llama/llama-4-maverick");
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
            .unwrap_or_default();

        if model.trim().is_empty() {
            return Err(CommitBrewError::Config(ConfigError::InvalidValue {
                key: "model".to_string(),
                reason: "model cannot be empty".to_string(),
            }));
        }

        let api_key = match existing.get_api_key() {
            Some(ref key) => {
                let masked = mask_api_key(key);
                let input: String = Input::new()
                    .with_prompt(format!("  OpenRouter API key [{masked}]"))
                    .default(String::new())
                    .interact_text()
                    .unwrap_or_default();
                if input.trim().is_empty() {
                    key.clone()
                } else {
                    input
                }
            }
            None => Password::new()
                .with_prompt("  OpenRouter API key")
                .interact()
                .unwrap_or_default(),
        };

        let formats = ["conventional", "simple", "gitmoji"];
        let current_format_index = match existing.commit.format {
            CommitFormat::Conventional => 0,
            CommitFormat::Simple => 1,
            CommitFormat::Gitmoji => 2,
        };

        let format_index = Select::new()
            .with_prompt("  Commit format")
            .items(&formats)
            .default(current_format_index)
            .interact()
            .unwrap_or(0);

        let format = match format_index {
            0 => CommitFormat::Conventional,
            1 => CommitFormat::Simple,
            _ => CommitFormat::Gitmoji,
        };

        let body_default = if existing.commit.body { 0 } else { 1 };
        let include_body = Select::new()
            .with_prompt("  Include commit body?")
            .items(&["Yes", "No"])
            .default(body_default)
            .interact()
            .unwrap_or(0)
            == 0;

        let language: String = Input::new()
            .with_prompt("  Language")
            .default(existing.commit.language.clone())
            .interact_text()
            .unwrap_or_else(|_| "en".to_string());

        let config = Config {
            provider: ProviderConfig {
                model,
                api_key: Some(api_key),
                api_url: default_api_url(),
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
        eprintln!("{}", "  Config saved to ~/.commitbrew.toml".green().bold());
        eprintln!();

        Ok(config)
    }

    pub fn load() -> Result<Self, CommitBrewError> {
        let mut config = Self::default();

        if let Some(global_path) = global_config_path() {
            if global_path.exists() {
                config = Self::merge_from_file(&config, &global_path)?;
            }
        }

        if let Some(local_path) = local_config_path() {
            if local_path.exists() {
                config = Self::merge_from_file(&config, &local_path)?;
            }
        }

        config.merge_env_vars();

        Ok(config)
    }

    pub fn save(&self, path: &PathBuf) -> Result<(), CommitBrewError> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| ConfigError::ParseError(e.to_string()))?;
        std::fs::write(path, content).map_err(|e| ConfigError::ParseError(e.to_string()))?;
        Ok(())
    }

    pub fn save_global(&self) -> Result<(), CommitBrewError> {
        let path = global_config_path()
            .ok_or_else(|| ConfigError::FileNotFound(PathBuf::from("~")))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| ConfigError::ParseError(e.to_string()))?;
        }
        self.save(&path)
    }

    pub fn get_api_key(&self) -> Option<String> {
        self.provider.api_key.clone().filter(|k| !k.is_empty())
    }

    fn merge_from_file(base: &Config, path: &PathBuf) -> Result<Config, CommitBrewError> {
        let content = std::fs::read_to_string(path)
            .map_err(|_| ConfigError::FileNotFound(path.clone()))?;
        let file_config: Config = toml::from_str(&content)
            .map_err(|e| ConfigError::ParseError(e.to_string()))?;
        Ok(Self::merge(base, &file_config))
    }

    fn merge(base: &Config, override_config: &Config) -> Config {
        Config {
            provider: ProviderConfig {
                model: if override_config.provider.model != default_model() {
                    override_config.provider.model.clone()
                } else {
                    base.provider.model.clone()
                },
                api_key: override_config
                    .provider
                    .api_key
                    .clone()
                    .or_else(|| base.provider.api_key.clone()),
                api_url: if override_config.provider.api_url != default_api_url() {
                    override_config.provider.api_url.clone()
                } else {
                    base.provider.api_url.clone()
                },
            },
            commit: CommitConfig {
                format: override_config.commit.format.clone(),
                language: if override_config.commit.language != default_language() {
                    override_config.commit.language.clone()
                } else {
                    base.commit.language.clone()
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
    std::env::current_dir().ok().map(|p| p.join(CONFIG_FILE_NAME))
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
    fn default_config_has_expected_values() {
        let config = Config::default();
        assert!(config.provider.model.is_empty());
        assert_eq!(config.provider.api_url, "https://openrouter.ai/api/v1");
        assert_eq!(config.commit.format, CommitFormat::Conventional);
        assert_eq!(config.commit.language, "en");
        assert!(config.commit.body);
        assert_eq!(config.commit.max_subject_length, 72);
        assert!(!config.behavior.auto_commit);
        assert_eq!(config.behavior.generate_count, 1);
    }

    #[test]
    fn get_api_key_returns_none_when_empty() {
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
    fn get_api_key_returns_some_when_set() {
        let config = Config {
            provider: ProviderConfig {
                api_key: Some("sk-test-123".to_string()),
                ..ProviderConfig::default()
            },
            ..Config::default()
        };
        assert_eq!(config.get_api_key(), Some("sk-test-123".to_string()));
    }

    #[test]
    fn config_serializes_to_toml() {
        let config = Config::default();
        let toml_str = toml::to_string(&config).expect("should serialize");
        assert!(toml_str.contains("openrouter.ai"));
        assert!(toml_str.contains("conventional"));
    }

    #[test]
    fn config_deserializes_from_toml() {
        let toml_str = r#"
[provider]
model = "openai/gpt-4o"
api_key = "sk-test"

[commit]
format = "simple"
language = "ja"
body = false

[behavior]
auto_commit = true
"#;
        let config: Config = toml::from_str(toml_str).expect("should deserialize");
        assert_eq!(config.provider.model, "openai/gpt-4o");
        assert_eq!(config.commit.format, CommitFormat::Simple);
        assert_eq!(config.commit.language, "ja");
        assert!(!config.commit.body);
        assert!(config.behavior.auto_commit);
    }

    #[test]
    fn merge_prefers_override_values() {
        let base = Config::default();
        let override_config = Config {
            provider: ProviderConfig {
                model: "openai/gpt-4o".to_string(),
                api_key: Some("sk-override".to_string()),
                api_url: default_api_url(),
            },
            ..Config::default()
        };
        let merged = Config::merge(&base, &override_config);
        assert_eq!(merged.provider.model, "openai/gpt-4o");
        assert_eq!(merged.provider.api_key, Some("sk-override".to_string()));
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join("commitbrew_test");
        std::fs::create_dir_all(&dir).ok();
        let path = dir.join("test_config.toml");

        let original = Config {
            provider: ProviderConfig {
                model: "test-model".to_string(),
                api_key: Some("sk-test".to_string()),
                api_url: "https://example.com/api".to_string(),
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

        assert_eq!(loaded.provider.model, "test-model");
        assert_eq!(loaded.provider.api_key, Some("sk-test".to_string()));
        assert_eq!(loaded.commit.format, CommitFormat::Gitmoji);
        assert_eq!(loaded.commit.language, "de");
        assert!(!loaded.commit.body);
        assert_eq!(loaded.commit.max_subject_length, 50);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mask_api_key_hides_most_characters() {
        assert_eq!(mask_api_key("sk-abc-1234-5678"), "****5678");
    }

    #[test]
    fn mask_api_key_short_key() {
        assert_eq!(mask_api_key("short"), "*****");
    }

    #[test]
    fn mask_api_key_exactly_eight_chars() {
        assert_eq!(mask_api_key("12345678"), "********");
    }
}
