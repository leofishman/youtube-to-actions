# yt2action 🎬 → 📋

[![Rust edition 2024](https://img.shields.io/badge/Rust-edition%202024-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Fabric patterns](https://img.shields.io/badge/AI-Fabric%20patterns-lightgrey)](https://github.com/danielmiessler/Fabric)
![Obsidian notes](https://img.shields.io/badge/notes-Obsidian-7C3AED?logo=obsidian&logoColor=white)
![Super Productivity tasks](https://img.shields.io/badge/tasks-Super%20Productivity-lightgrey)
![Status: background](https://img.shields.io/badge/status-background-lightgrey)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

Watch **private playlists**, on YouTube or in your own [Invidious](#invidious-instead-of-google) account (no Google account needed), process new videos with AI, and automatically create:

- 📝 **Notes in Obsidian vault** — For a Default list, AI chooses the best folder (Learn/, Ideas/, Resources/, Health/, Things/) based on video content. Includes rich metadata: publish date, views, likes, comments, and high-resolution video poster.
  You can customize for each list, which obsidian folder will be used to create the notes, which fabric pattern will be used to process the videos, and whether the videos should be moved to a second playlist after processing.
- ✅ Optionally: **Tasks in Super Productivity** (configurable, with per-playlist project targeting)
- 📥 Optionally: **Items in the [willdodone](#willdodone-inbox) inbox**, through its MCP server

And it is an **MCP server** itself, so agents can summarize a video on demand: see [MCP server](#mcp-server).

Built with **Rust 🦀** — single binary, zero runtime deps, runs quietly in background via cron.
Built with [Hermes 🦋](https://github.com/NousResearch/hermes-agent) as personal assistant. [Antigravity](https://antigravity.google.com/) as IDE. [llama.cpp](https://github.com/ggerganov/llama.cpp) to run LLM locally. Gemini 3 Pro, Deepseek 4 flash, Qwen 3.6 as LLM. [Superproductivity](https://github.com/super-productivity/super-productivity/) as task manager (SP). [Obsidian](https://obsidian.md/) as note taking app.

## Features

- 🔓 **No Google account needed** — read playlists and transcripts from an [Invidious](#invidious-instead-of-google) instance; Google OAuth stays as the alternative.
- 📂 **Multiple Playlists** — monitor multiple playlists simultaneously, each with its own processing rules, target folder, or SP project.
- 🧠 **AI classification** — analyzes title + description + transcript + [fabric patterns](https://github.com/danielmiessler/Fabric/) to categorize each video
- 📁 **Smart folder routing** — AI picks the Obsidian folder, with case-insensitive fallback
- 🔗 **Clean Filenames** — automatically generates slugs for filenames with the video ID appended (e.g., `mi-video-interesante-dQw4w9WgXcQ.md`), so two videos never overwrite each other, while keeping the full YouTube title in the metadata and header.
- 🎨 **Fabric patterns** — optional deep analysis via community Fabric patterns (`--pattern extract_wisdom`). Playlists can run multiple patterns sequentially (e.g. `patterns = ["summarize", "extract_wisdom"]`), concatenating results cleanly in Obsidian.
- 📊 **Rich Metadata & Stats** — automatically fetches and embeds video stats (views, likes, comments, published date) in the Obsidian note frontmatter and body.
- 📋 **Final report** — detailed summary of what was processed and where it was saved
- 🔄 **Playlist cleanup** — optionally move processed videos to a second playlist
- 🏷️ **Auto-tagging** — relevant keywords extracted from the content
- 📥 **Flexible Downloads** — fetches transcripts from Invidious when configured, else via `ytt` and optionally downloads the video via `yt-dlp` (disabled by default to avoid heavy downloads). --WIP
- 💾 **State tracking** — only processes new videos (use `--force` to reprocess)

## Quick Start

With Invidious (no Google account), see [Invidious instead of Google](#invidious-instead-of-google): `yt2action init`, add the `[invidious]` section and the `IV…` playlist IDs, then `yt2action list` and `yt2action run`.

With Google OAuth:

```bash
# 1. Place credentials.json in the project root
#    (Download from Google Cloud Console > OAuth 2.0 Client ID > Desktop App)

# 2. Initialize config
yt2action init

# 3. Edit config with your playlist ID and LLM endpoint
vim ~/.config/yt2action/config.toml

# 4. Authenticate with Google (opens browser — only needed once)
yt2action auth

# 5. Check connections
yt2action health

# 6. List videos in your playlist
yt2action list

# 7. Run the pipeline
yt2action run --limit 3

# Or build and install the binary:
cargo build --release
sudo cp target/release/yt2action /usr/local/bin/
```

## Prerequisites

| What                          | Why                                                                    | How                                                                                                                             |
| ----------------------------- | ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| **Invidious account** (or Google, below) | Playlists and transcripts without a Google account | See [Invidious instead of Google](#invidious-instead-of-google) |
| **Google Cloud project**      | OAuth 2.0 access to your private YouTube playlists                     | [Google Cloud Console](https://console.cloud.google.com) → APIs & Services → Credentials → Create OAuth client ID (Desktop App) |
| **`credentials.json`**        | OAuth client secret — place in project root                            | Downloaded during OAuth client creation above                                                                                   |
| **YouTube Data API v3**       | Must be enabled for your project                                       | [Enable here](https://console.cloud.google.com/apis/library/youtube.googleapis.com)                                             |
| **ytt & yt-dlp**              | Transcript extraction and video downloading                            | Install via your package manager or GitHub                                                                                      |
| **yt-dlp, ffmpeg + ASR** (optional) | Only for videos without subtitles: audio + local transcription | See [Videos without subtitles](#videos-without-subtitles-audio--asr-fallback) |
| **Super Productivity**        | Receives tasks via Local REST API                                      | Settings → Misc → **Enable local REST API** (port 3876)                                                                         |
| **LLM server**                | AI processing: OpenAI-compatible API (llama.cpp, Ollama, OpenAI, etc.) | See [Configuration](#configuration) below                                                                                       |
| **Obsidian vault** (optional) | Notes are sorted into folders by theme                                 | Set `obsidian_vault` in config                                                                                                  |

## Google OAuth Setup

To interact with private YouTube playlists, you need to create a Google Cloud Project and obtain a `credentials.json` file:

1.  **Create a Project**: Go to the [Google Cloud Console](https://console.cloud.google.com/) and create a new project.
2.  **Enable the API**: Navigate to **APIs & Services > Library** and search for **YouTube Data API v3**. Enable it.
3.  **Configure Consent Screen**:
    - Go to **APIs & Services > OAuth consent screen**.
    - Choose **External** user type.
    - **Scoping**: Add the `https://www.googleapis.com/auth/youtube` scope (required for reading and moving videos).
    - **Test Users**: Since the app won't be "Published", you **MUST** add your email address to the **Test users** list, otherwise you will get a "403 Access Blocked" error during login.
4.  **Create Credentials**:
    - Go to **APIs & Services > Credentials**.
    - Click **Create Credentials > OAuth client ID**.
    - Select **Desktop App** as the Application Type.
    - Download the JSON file and rename it to `credentials.json`.
    - Place it in the root of your `yt2action` directory.

> **Tip**: Rust hint for Google OAuth — If you need to refresh tokens frequently, ensure your consent screen is set to "Production" (requires approval) or just re-authenticate if the test token expires after 7 days.

## Commands

```
Usage: yt2action <COMMAND>

Commands:
  auth           Authenticate with Google OAuth (opens browser)
  run            Full pipeline: fetch playlist → process → create tasks/notes
  list           List videos in playlist (without processing)
  import-invidious  Copy YouTube playlists into the Invidious account (--all: every playlist)
  init           Create default config file at ~/.config/yt2action/
  health         Test SP API connection
  process        Process one video by id, URL or playlist position (--stdout writes nothing)
  state          Show, reset or unmark the processed-video history
  sync-patterns  Synchronize Fabric patterns from the official repository
  mcp            Serve yt2action as an MCP server over stdio (read-only tools)
  help           Print help
```

### `yt2action auth`

Opens your browser for Google OAuth consent. Only needed **once** — the token is cached in `token_cache.json`.

```bash
yt2action auth
# A browser window will open → sign in → authorize → done.
```

### `yt2action run`

```bash
# Process the 5 newest unprocessed videos
yt2action run

# Process only the 3 newest
yt2action run --limit 3

# Reprocess already-processed videos
yt2action run --force

# Apply a Fabric pattern for deep content analysis
yt2action run --pattern extract_wisdom

# Combine options
yt2action run --limit 1 --force --pattern summarize

# Use a custom config file
yt2action run --config ~/.config/yt2action/custom.toml
```

### Fabric Patterns

You can apply any [Fabric pattern](https://github.com/danielmiessler/fabric) for rich content analysis:

```bash
# Extract wisdom from the video (IDEAS, INSIGHTS, QUOTES, etc.)
yt2action run --pattern extract_wisdom

# Get a structured summary
yt2action run --pattern summarize

# Analyze claims made in the video
yt2action run --pattern analyze_claims
```

The pattern output is appended to the Obsidian note under an "## Análisis Profundo" section.

### `yt2action process`

Processes a single video directly. You can pass a video ID, a full YouTube URL, or a 1-based position in your private playlist. You can also pass one or more Fabric patterns to execute.

```bash
# Process a video by ID
yt2action process xQuKdFNK7tk

# Process a video by its full YouTube URL
yt2action process https://www.youtube.com/watch?v=xQuKdFNK7tk

# Process a video and execute a single Fabric pattern
yt2action process xQuKdFNK7tk --patterns summarize

# Process a video and execute multiple Fabric patterns sequentially
yt2action process xQuKdFNK7tk --patterns summarize,extract_wisdom
```

> [!TIP]
> **Zero-OAuth Setup for Public Videos**: When you process a public video or URL using `yt2action process`, the application automatically uses `yt-dlp` local metadata scraping under the hood. It completely bypasses Google OAuth consent screens, browser requests, and requires **no Google credentials or API keys** to run successfully.


### Videos without subtitles (audio + ASR fallback)

Order: `ytt` first (with the `transcript.txt` cache). Only when `ytt` says the video has no subtitles ("Transcripts disabled" / "No transcript found") is the fallback tried; any other `ytt` error stays an error.

The fallback downloads **only the audio** with `yt-dlp` and passes it to a transcription command you configure (`asr_command`, in `[storage]`):

```toml
[storage]
yt_dlp_path = "yt-dlp"
# {audio} = audio file; {out} (optional) = output file. Without {out}, stdout is read.
# OpenAI-compatible faster-whisper service (response_format=text returns plain text):
asr_command = 'curl -sS -m 3600 -F file=@{audio} -F model=whisper-1 -F language=en -F response_format=text http://asr.example.lan:8091/v1/audio/transcriptions'
# If your ASR service needs a credential, do not put it in this file: read it from a file or
# an environment variable outside the repo (the command runs with `sh -c`).
# Local alternative with whisper.cpp:
#   asr_command = "ffmpeg -loglevel error -y -i {audio} -ar 16000 -ac 1 {audio}.wav && whisper-cli -m ~/models/ggml-large-v3-turbo.bin -f {audio}.wav -nt -np"
# max_downloads_per_day = 5                 # daily yt-dlp cap (fallback audio + video)
# yt_dlp_cookies_from_browser = "firefox"   # optional
```

Without `asr_command` there is no fallback, and the error says the video has no subtitles yet: retry in a few hours or set `asr_command`. A live stream in progress, a premiere, or a live that just ended (no audio yet) gives a clear error and is not retried.

> [!WARNING]
> **Risk of an IP ban.** Downloading with `yt-dlp` is what most exposes your IP to YouTube's limits (HTTP 429, captcha, "Sign in to confirm you're not a bot"). That is why the fallback:
> - is the only thing that downloads audio: a video with subtitles never calls `yt-dlp`;
> - downloads once per video and reuses `audio.*` and `transcript.txt` when they exist (delete the audio by hand to download it again);
> - has a **daily cap**: `max_downloads_per_day` (default 5) counts every `yt-dlp` run, fallback audio and `--download-video` together, in `downloads.json` in the tool's data directory; it resets daily, and at the cap it fails with a clear message without calling `yt-dlp` (cache hits do not count);
> - passes conservative limits: `--limit-rate 2M --sleep-requests 1 --retries 2 --fragment-retries 2 --extractor-retries 1`, one video at a time, never in a loop or in parallel;
> - on 429/captcha/"Sign in" **stops and does not retry**; wait a few hours before running again. `yt_dlp_cookies_from_browser` may help when a login is asked, but it ties your account to `yt-dlp`'s activity: use it with care.
>
> With `run` over many videos without subtitles, use a low `--limit`. `--download-video` (the whole video) uses the same code and the same limits: one `yt-dlp` attempt (no cascade of browsers or other programs), cookies only if `yt_dlp_cookies_from_browser` is set, and it reuses `video.*` when it exists.

### `yt2action list`

```bash
yt2action list
# 1. [12m] How to build a REST API in Rust — John Codes
# 2. [45m] Understanding Zero-Knowledge Proofs — Tech Deep Dive
# ...
```

### `yt2action init`

Creates `~/.config/yt2action/config.toml` with default values.

### `yt2action health`

```bash
yt2action health
# 📋 Super Productivity...
#    ✅ API responding (port 3876).
```

### `yt2action sync-patterns`

Synchronizes the official community Fabric patterns directly from Daniel Miessler's GitHub repository (`https://github.com/danielmiessler/fabric`) to your local `~/.config/fabric/patterns/` directory.

```bash
# Sync patterns (creates directory and downloads if missing)
yt2action sync-patterns

# Force sync and overwrite existing local patterns with latest updates
yt2action sync-patterns --force
```

## Configuration

File: `~/.config/yt2action/config.toml`

````toml
[youtube]
credentials_path = "credentials.json"
playlist_id = "PL_xxxxxxxxxxxxxxxxxxxx"

# Optional: move processed videos here
# processed_playlist_id = "PL_yyyyyyyyyyyyyyyyyy"

[processing]
# OpenAI-compatible API endpoint (llama.cpp, Ollama, OpenAI, etc.)
llm_base_url = "http://127.0.0.1:8080"
llm_model = "your-model-name"

# API key (optional — llama.cpp doesn't need one)
# llm_api_key = "sk-..."

# Max transcript characters to send to LLM (optional, default: 25000)
max_transcript_chars = 25000

[output]
obsidian_vault = "/home/leo/Memory/lenovo1"
sp_enabled = false

# Optional: override category → vault folder mapping
# [output.category_folders]
# tutorial = "Knowledge/Tutorials"
# health = "Wellness"

### Multiple Playlists (Advanced)

You can monitor multiple playlists and assign specific Fabric patterns, custom Obsidian folders, Super Productivity projects, or transcript token/character size limits to each:

```toml
[[youtube.playlists]]
id = "PL_work_related_playlist"
patterns = ["extract_wisdom", "summarize"]
obsidian_folder = "Work/Meetings"  # Specific Obsidian folder (bypasses auto-categorization)
sp_enabled = true
sp_project_id = "WORK_PROJECT"
max_transcript_chars = 150000      # Override global limit for long meetings/videos

[[youtube.playlists]]
id = "PL_personal_learning"
patterns = ["summarize"]
sp_enabled = false # Override global sp_enabled for this playlist
````

Playlist-specific settings (`sp_enabled`, `sp_project_id`, `obsidian_folder`) override the global defaults in the `[output]` section.

````

### LLM Support

yt2action uses the **OpenAI-compatible API** format (`/v1/chat/completions`), so it works with:

| Server | Example `llm_base_url` |
|--------|----------------------|
| **llama.cpp** | `http://127.0.0.1:8080` |
| **Ollama** | `http://localhost:11434` |
| **OpenAI** | `https://api.openai.com/v1` (+ set `llm_api_key`) |
| **Any OpenAI-compatible** | Point to your server |

## Cron Setup

```bash
# Every 6 hours, process the 3 newest videos with wisdom extraction
0 */6 * * * /usr/local/bin/yt2action run --limit 3 --pattern extract_wisdom >> ~/.yt2action.log 2>&1
````

## How It Works

```
You add video to private playlist 📥
        │
        ▼ (via cron or manual)
yt2action run
        │
       ├── Invidious API (token) or YouTube Data API v3 (OAuth2) → fetch playlist
       ├── Invidious companion, else ytt → fetch transcript (local transcript.txt)
       ├── yt-dlp → optionally download video (local storage)
       ├── Phase 1: AI classification → category + folder + tags
        │     (or via Fabric pattern if --pattern is set)
        └── Actions:
            ├── 📝 Obsidian: note in AI-chosen folder (slugified filename)
            ├── ✅ Optional: SP task
            ├── 📥 Optional: wdd inbox item, opening with "Origen: video «…» de <channel>, publicado el <date>"
            └── 🔄 Optional: move to processed playlist
```

### AI Classification

1. **Phase 1 (always)**: The LLM analyzes title + description + transcript and returns structured JSON:
   - `summary` — 2-3 paragraphs in Spanish
   - `key_points` — actionable takeaways
   - `category` — tutorial, concept, tool, news, health, entertainment, other
   - `tags` — relevant keywords
   - `suggested_action` — watch_full, read_transcript, save_for_later, archive
   - `target_folder` — the best Obsidian folder for this content

2. **Phase 2 (optional)**: With `--pattern`, a Fabric pattern is applied for enriched analysis

### Category → Folder mapping (fallback)

If the AI doesn't return a valid folder, it falls back to:

| Category      | Vault Folder         | Example                         |
| ------------- | -------------------- | ------------------------------- |
| Tutorial      | `Learn/`             | Rust tutorial, cooking class    |
| Concept       | `Ideas/`             | ZKP explanation, mental model   |
| Tool / News   | `Resources/`         | New CLI tool, tech announcement |
| Health        | `Health/`            | Exercise routine, nutrition     |
| Entertainment | `Things/`            | Vlog, music, comedy             |
| Other         | `Resources/YouTube/` | Misc fallback                   |

## MCP server

`yt2action mcp` speaks MCP over stdio (JSON-RPC, one message per line), so an agent can use yt2action as a tool. It offers two **read-only** tools; neither writes notes, tasks or state:

| Tool | What it does |
| --- | --- |
| `yt_video_summarize` | `video` (id, URL or playlist position) and optional `patterns` → summary, key points and Fabric output. Same as `process <video> --stdout`. |
| `yt_playlist_list` | The configured playlist: position, duration, title, channel. Same as `list`. |

Each call runs the yt2action binary again as a child process, so the tool output never mixes with the protocol stream. Arguments that start with `-` are refused, so a caller cannot pass extra flags. The summary comes from a third-party video: the calling agent should treat it as data, not instructions.

Register it with an MCP client, for example Claude Code:

```json
{ "mcpServers": { "yt2action": { "command": "yt2action", "args": ["mcp"] } } }
```

Add `"--config", "/path/to/config.toml"` to `args` to pick another config; it is passed on to every call.

## Invidious instead of Google

yt2action can read the playlists from an [Invidious](https://invidious.io) account instead of a Google one: no Google Cloud project, no OAuth consent screen, no tokens that expire every 7 days. Add an `[invidious]` section and that is the source for `run`, `list` and `process <position>`; without it, yt2action uses Google OAuth as before.

```toml
[invidious]
base_url = "http://invidious-host:3010"   # a LAN name, not an IP
token_file = "~/.config/yt2action/invidious-token"   # or set YT2ACTION_INVIDIOUS_TOKEN
```

1. Create the playlists in the Invidious account (their IDs start with `IV`) and use those IDs in `[[youtube.playlists]]` and `processed_playlist_id`.
2. Generate an API token in the account at `/authorize_token` with the scopes `GET:playlists*`, `POST:playlists*` and `DELETE:playlists*`. Store it in the file or the variable, never in `config.toml`.
3. `yt2action list` checks that the token works.
4. `yt2action import-invidious` copies the configured YouTube playlists into the Invidious account (it still uses Google OAuth once, to read them). It reuses playlists by title and skips videos already there, so it can run again; it prints the new `IV…` IDs to put in the config.

What changes with Invidious: a playlist video carries no description or statistics; the publish date is asked per processed video. Transcripts come first from Invidious, through its companion (`/companion/api/v1/captions`, which holds YouTube's anti-bot token; plain `/api/v1/captions` comes back empty), in the order of `subtitle_langs`. If that fails or has no track in those languages, yt2action falls back to `ytt` and then to audio with `yt-dlp`, as before. Verified on 2026-12-09 against a live Invidious 2.20261114.0: listing, adding and removing work, with the token JSON sent as-is in `Authorization: Bearer`.

## willdodone inbox

willdodone (wdd) can receive every processed video as a draft in its inbox. yt2action starts wdd's MCP server and calls its `wdd_item_capture` tool: the item title is `[📺] <video title>`, the notes carry the summary, key points, suggested action and link. The item opens with an origin line, `Origen: video «<title>» de <channel>, publicado el <date>`, so someone who sees only the item knows which video it comes from and when it was published (the note's `published` date). The idempotency key is `yt2action:<video id>`, so reprocessing a video updates the same item instead of creating another.

```toml
[output]
# The command that starts wdd's MCP server, as the wdd user yt2action captures for
wdd_mcp_command = ["ddev", "drush", "mcp:server", "yt2action"]
# Where to run it (the wdd site, for ddev)
wdd_mcp_cwd = "~/Projects/willdodone"
```

The wdd user needs the `agent` role and, so that captures land in a person's inbox, its "Works for" field (`wdd_works_for`) set to that person; without it they stay in the agent's own inbox. wdd treats MCP captures as untrusted: they are born `draft` and never choose a project or a date, which fits text that comes from a video. If wdd cannot be reached, the run logs a warning and goes on with notes and tasks. `run` connects once per run; `process` (without `--stdout`) once per video; `--dry-run` only logs.

## Project Structure

```
src/
├── main.rs         → CLI (clap), orchestration, report, state management
├── config.rs       → TOML config loader
├── types.rs        → Video, ProcessedVideo, Classification, ProcessResult
├── source.rs       → Picks the playlist source: Invidious or YouTube
├── invidious.rs    → Invidious API client (token, no Google account)
├── youtube.rs      → YouTube Data API v3 + OAuth2 + playlist management
├── downloader.rs   → Transcript (ytt) and Video (yt-dlp) manager
├── processor.rs    → LLM client (OpenAI-compatible) + Fabric pattern support
├── sp_api.rs       → Super Productivity REST API client
├── obsidian.rs     → Markdown note writer for Obsidian vault
├── security.rs     → HTML stripping and prompt-injection hardening
├── mcp.rs          → MCP over stdio: the `mcp` server and a client for other servers
└── wdd.rs          → willdodone destination (captures through `wdd_item_capture`)
```

## License

[MIT](LICENSE)
