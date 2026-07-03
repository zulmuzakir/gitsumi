# Gitsumi

AI-powered git commit message generator written in Rust.

Generates conventional commit messages from your staged changes using AI, with real-time streaming, interactive review, and multi-provider support (OpenAI-compatible and Anthropic APIs).

**gitsumi** (git + 墨/sumi = "ink") — the ink that writes your git commits.

## Features

- Real-time streaming - watch the commit message being generated
- Non-streaming mode - instant response with `--no-stream`
- Interactive review - accept, edit, regenerate, or abort
- Smart diff filtering - ignores lockfiles, minified files, and generated code
- Multi-provider support - OpenAI-compatible (OpenAI, OpenRouter, Ollama, etc.) and Anthropic APIs
- Layered config - defaults, global config, local config, env vars, CLI flags
- Conventional commits, simple, or gitmoji formats
- Configurable language for commit messages
- Single binary, no runtime dependencies

## Install

From source:

```bash
git clone https://codeberg.org/komorebi26/gitsumi.git
cd gitsumi
cargo install --path .
```

## Quick Start

```bash
# First time: set up your model and API key
gitsumi config setup

# Stage your changes, then generate a commit
git add .
gitsumi
```

## Usage

```
gitsumi                        # Generate commit from staged diff, interactive review
gitsumi -y                     # Auto-commit without review
gitsumi -a                     # Stage all changes first, then generate
gitsumi -d                     # Dry run - preview without committing
gitsumi -e                     # Open in $EDITOR before committing
gitsumi -c "fixes auth"        # Add extra context to the prompt
gitsumi -m "openai/gpt-4o"     # Override model for this run
gitsumi --no-stream            # Wait for full response (no streaming)
gitsumi --color never          # Disable color output (for scripts/pipes)
gitsumi --color always         # Force color even when piped
gitsumi config show            # Display current configuration
gitsumi config setup           # Interactive setup wizard
```

## Configuration

Config is loaded in this order (later overrides earlier):

1. Built-in defaults
2. `~/.gitsumi.toml` (global)
3. `.gitsumi.toml` in repo root (project-level)
4. Environment variables
5. CLI flags

### Config File

```toml
[provider]
provider_type = "openai-compatible"  # openai-compatible | anthropic
model = ""                           # required - set via gitsumi config setup
api_key = ""                         # or use GITSUMI_API_KEY env var
api_url = ""                         # auto-set based on provider_type if empty
max_tokens = 1024                 # max tokens to generate
temperature = 0.7                # sampling temperature (0.0–2.0)

[commit]
format = "conventional"          # conventional | simple | gitmoji
language = "en"                  # any language code
body = true                      # include detailed commit body
max_subject_length = 72

[behavior]
auto_commit = false              # skip review prompt
```

### Security

The config file may contain your API key in plaintext. Gitsumi restricts the
file to mode `600` (owner-only) on Unix when saving. For higher security, set
the key via the `GITSUMI_API_KEY` environment variable instead and leave
`api_key` empty in the config file.

### Environment Variables

| Variable | Maps To |
|---|---|
| `GITSUMI_PROVIDER_TYPE` | `provider.provider_type` |
| `GITSUMI_API_KEY` | `provider.api_key` |
| `GITSUMI_MODEL` | `provider.model` |
| `GITSUMI_API_URL` | `provider.api_url` |
| `GITSUMI_MAX_TOKENS` | `provider.max_tokens` |
| `GITSUMI_TEMPERATURE` | `provider.temperature` |
| `GITSUMI_LANGUAGE` | `commit.language` |
| `GITSUMI_FORMAT` | `commit.format` |

### Setup Wizard

Run `gitsumi config setup` for an interactive wizard that guides you through:

- Provider type (OpenAI-compatible or Anthropic)
- Model name (filtered suggestions per provider type, or enter manually)
- API URL (defaults based on provider type)
- API key input (masked)
- Commit format preference
- Language and body settings

Re-running the wizard detects your existing config and pre-fills current values. Press Enter to keep any field.

## Supported Models

Gitsumi supports two provider types:

### OpenAI-compatible

Works with [OpenAI](https://openai.com/), [OpenRouter](https://openrouter.ai/), [Ollama](https://ollama.ai/), LiteLLM, and any OpenAI-compatible API server. Default API URL: `https://api.openai.com/v1`.

| Model | ID |
|---|---|
| GPT-4o | `gpt-4o` |
| GPT-4.1 | `gpt-4.1` |
| GPT-4.1 Mini | `gpt-4.1-mini` |
| DeepSeek Chat v3 | `deepseek/deepseek-chat-v3` |

For OpenRouter, set `api_url` to `https://openrouter.ai/api/v1` and use provider-prefixed model IDs (e.g. `openai/gpt-4o`, `anthropic/claude-sonnet-4`).

### Anthropic

Uses the native [Anthropic Messages API](https://docs.anthropic.com/). Default API URL: `https://api.anthropic.com`.

| Model | ID |
|---|---|
| Claude Sonnet 4 | `claude-sonnet-4-20250514` |
| Claude Haiku 4 | `claude-haiku-4-20250514` |
| Claude 3.5 Sonnet | `claude-3.5-sonnet-20241022` |

## Commit Formats

### Conventional (default)

```
feat(auth): add session timeout handling

Implement automatic session expiration after 30 minutes
of inactivity. Includes middleware check and redirect logic.
```

### Simple

```
add session timeout handling
```

### Gitmoji

```
✨ add session timeout handling
```

## Smart Diff Handling

Gitsumi automatically:

- Filters out lockfiles (`package-lock.json`, `yarn.lock`, `Cargo.lock`, `go.sum`, etc.)
- Skips minified files (`.min.js`, `.min.css`)
- Ignores generated code (`.generated.`, `.pb.go`)
- Truncates per-file diffs over 10KB
- Falls back to file summary for diffs over 100KB

## Interactive Review

After generating a commit message, you can:

- **Accept** - commit as-is
- **Edit** - modify the message inline
- **Regenerate** - try again with the same diff
- **Abort** - cancel without committing

## Architecture

```
src/
├── main.rs              # Entry point, CLI dispatch
├── lib.rs               # Library crate root (module re-exports)
├── cli.rs               # Clap CLI definitions
├── config.rs            # Layered config + setup wizard
├── error.rs             # Error types (thiserror hierarchy)
├── git.rs               # Git diff/commit operations
├── prompt.rs            # Prompt template builder
├── commit.rs            # Message parsing, review, and execution
├── streaming.rs         # SSE streaming display
└── providers/
    ├── mod.rs           # Provider trait + factory
    ├── openai_compatible.rs  # OpenAI-compatible API
    └── anthropic.rs     # Anthropic Messages API
```

## Development

```bash
# Build
cargo build

# Run tests (34 tests)
cargo test

# Check formatting
cargo fmt --check

# Lint
cargo clippy -- -D warnings

# Run locally
cargo run -- --help
```

## License

MIT
