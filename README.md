# Commit Brew

AI-powered git commit message generator written in Rust.

Generates conventional commit messages from your staged changes using AI, with real-time streaming, interactive review, and OpenRouter support (accessing 100+ models).

## Features

- Real-time streaming - watch the commit message being brewed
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
git clone https://github.com/user/commitbrew.git
cd commitbrew
cargo install --path .
```

## Quick Start

```bash
# First time: set up your API key and preferences
cbrew config setup

# Stage your changes, then generate a commit
git add .
cbrew
```

## Usage

```
cbrew                    # Generate commit from staged diff, interactive review
cbrew -y                 # Auto-commit without review
cbrew -a                 # Stage all changes first, then generate
cbrew -d                 # Dry run - preview without committing
cbrew -e                 # Open in $EDITOR before committing
cbrew -c "fixes auth"    # Add extra context to the prompt
cbrew -m "openai/gpt-4o" # Override model for this run
cbrew config show        # Display current configuration
cbrew config setup       # Interactive setup wizard
```

## Configuration

Config is loaded in this order (later overrides earlier):

1. Built-in defaults
2. `~/.commitbrew.toml` (global)
3. `.commitbrew.toml` in repo root (project-level)
4. Environment variables
5. CLI flags

### Config File

```toml
[provider]
model = "anthropic/claude-sonnet-4"
api_key = ""                    # or use COMMITBREW_API_KEY env var
api_url = "https://openrouter.ai/api/v1"

[commit]
format = "conventional"         # conventional | simple | gitmoji
language = "en"                 # any language code
body = true                     # include detailed commit body
max_subject_length = 72

[behavior]
auto_commit = false             # skip review prompt
generate_count = 1
```

### Environment Variables

| Variable | Maps To |
|---|---|
| `COMMITBREW_API_KEY` | `provider.api_key` |
| `COMMITBREW_MODEL` | `provider.model` |
| `COMMITBREW_API_URL` | `provider.api_url` |
| `COMMITBREW_LANGUAGE` | `commit.language` |
| `COMMITBREW_FORMAT` | `commit.format` |

### Setup Wizard

Run `cbrew config setup` for an interactive wizard that guides you through:

- Model selection (popular presets or custom)
- API key input (masked)
- Commit format preference
- Language and body settings

## Supported Models

Commit Brew uses [OpenRouter](https://openrouter.ai/) as its AI gateway. One API key gives you access to:

- `anthropic/claude-sonnet-4`
- `anthropic/claude-3.5-haiku`
- `openai/gpt-4o`
- `openai/gpt-4o-mini`
- `google/gemini-2.5-flash`
- `google/gemini-2.5-pro`
- `meta-llama/llama-4-maverick`
- `deepseek/deepseek-chat-v3`
- And 100+ more models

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

Commit Brew automatically:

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
├── config.rs            # Layered config management
├── error.rs             # Error types (thiserror)
├── git.rs               # Git diff/commit operations
├── prompt.rs            # Prompt template builder
├── commit.rs            # Message parsing & review
├── streaming.rs         # SSE streaming display
└── providers/
    ├── mod.rs           # Provider trait + factory
    └── openrouter.rs    # OpenRouter (OpenAI-compatible API)
```

## Development

```bash
# Build
cargo build

# Run tests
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
