# Gitsumi

AI-powered git commit message generator written in Rust.

Generates conventional commit messages from your staged changes using AI, with real-time streaming, interactive review, and OpenRouter support (accessing 100+ models).

**gitsumi** (git + 墨/sumi = "ink") — the ink that writes your git commits.

## Features

- Real-time streaming - watch the commit message being generated
- Non-streaming mode - instant response with `--no-stream`
- Interactive review - accept, edit, regenerate, or abort
- Smart diff filtering - ignores lockfiles, minified files, and generated code
- OpenRouter gateway - use Claude, GPT-4, Gemini, Llama, DeepSeek, and more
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
model = ""                       # required - set via gitsumi config setup
api_key = ""                     # or use GITSUMI_API_KEY env var
api_url = "https://openrouter.ai/api/v1"

[commit]
format = "conventional"          # conventional | simple | gitmoji
language = "en"                  # any language code
body = true                      # include detailed commit body
max_subject_length = 72

[behavior]
auto_commit = false              # skip review prompt
generate_count = 1
```

### Environment Variables

| Variable | Maps To |
|---|---|
| `GITSUMI_API_KEY` | `provider.api_key` |
| `GITSUMI_MODEL` | `provider.model` |
| `GITSUMI_API_URL` | `provider.api_url` |
| `GITSUMI_LANGUAGE` | `commit.language` |
| `GITSUMI_FORMAT` | `commit.format` |

### Setup Wizard

Run `gitsumi config setup` for an interactive wizard that guides you through:

- Model name (free text - type any OpenRouter model ID)
- API key input (masked)
- Commit format preference
- Language and body settings

Re-running the wizard detects your existing config and pre-fills current values. Press Enter to keep any field.

## Supported Models

Gitsumi uses [OpenRouter](https://openrouter.ai/) as its AI gateway. One API key gives you access to 100+ models including:

| Model | ID |
|---|---|
| Claude Sonnet 4 | `anthropic/claude-sonnet-4` |
| Claude 3.5 Haiku | `anthropic/claude-3.5-haiku` |
| GPT-4o | `openai/gpt-4o` |
| GPT-4o Mini | `openai/gpt-4o-mini` |
| Gemini 2.5 Flash | `google/gemini-2.5-flash` |
| Gemini 2.5 Pro | `google/gemini-2.5-pro` |
| Llama 4 Maverick | `meta-llama/llama-4-maverick` |
| DeepSeek Chat v3 | `deepseek/deepseek-chat-v3` |

Get an API key at [openrouter.ai/keys](https://openrouter.ai/keys).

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
├── cli.rs               # Clap CLI definitions
├── config.rs            # Layered config + setup wizard
├── error.rs             # Error types (thiserror hierarchy)
├── git.rs               # Git diff/commit operations
├── prompt.rs            # Prompt template builder
├── commit.rs            # Message parsing, review, and execution
├── streaming.rs         # SSE streaming display
└── providers/
    ├── mod.rs           # Provider trait + factory
    └── openrouter.rs    # OpenRouter (OpenAI-compatible API)
```

## Development

```bash
# Build
cargo build

# Run tests (30 tests)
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
