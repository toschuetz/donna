# Donna MVP User Guide

Donna is a single-user, local-first personal work-life assistant built with Rust
and egui. The MVP is an assistant shell with local state, structured memory and
todo extraction, Microsoft Graph authentication foundations, Microsoft sync and
approved-action adapters, Obsidian metadata indexing, and background-task
configuration.

Donna is designed around one important privacy rule: raw Donna chat transcripts
stay in memory for the current app session only. Durable storage is limited to
structured records such as memories, todos, people, task findings, synced
Microsoft data, note metadata, sync state, offline state, and audit records.

## Install And Run

Install Rust with `rustup`. The repository pins stable Rust through
`rust-toolchain.toml`.

On Debian or Ubuntu, install the native desktop dependencies used by the Linux
build:

```sh
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  libgl1-mesa-dev \
  libwayland-dev \
  libx11-dev \
  libxcb-keysyms1-dev \
  libxcb-render0-dev \
  libxcb-shape0-dev \
  libxcb-xfixes0-dev \
  libxcb1-dev \
  libxi-dev \
  libxkbcommon-dev \
  libxrandr-dev \
  pkg-config
```

Build Donna, or run the desktop UI directly from the repository:

```sh
cargo build --locked
cargo run --locked
```

After installing the binary on your `PATH`, run:

```sh
donna
```

Donna opens a desktop window titled `Donna`. On first launch it creates
`~/.config/donna/donna.toml` on Linux and opens a SQLite database under
`~/.local/share/donna/` unless you configure another path.

## macOS Autostart

The `install/` directory contains LaunchAgent plists and an install script for
macOS. Running the script installs Donna and Ollama as login items that start
automatically on every boot.

```sh
bash install/install-macos.sh
```

This installs three LaunchAgents:

| Agent | Purpose |
|---|---|
| `com.ollama.serve` | Starts `ollama serve` at login and keeps it running |
| `com.ollama.preload` | Preloads `qwen2.5:0.5b` (router model) after Ollama is up |
| `com.donna.app` | Starts Donna at login |

The router model (`qwen2.5:0.5b`) is preloaded immediately so simple requests
and routing decisions are answered without delay. The full model (`llama3.3`)
loads on demand when Donna routes a complex request to it.

To uninstall:

```sh
for plist in com.ollama.serve com.ollama.preload com.donna.app; do
    launchctl unload ~/Library/LaunchAgents/$plist.plist
    rm ~/Library/LaunchAgents/$plist.plist
done
```

## First-Run Checklist

1. Start Donna once so it can create the default TOML config.
2. Review `~/.config/donna/donna.toml`.
3. Choose or edit AI model entries under `[ai]`.
4. Run `donna --auth` if you want Microsoft Graph auth configured.
5. Add task TOML files under `~/.config/donna/tasks/` if you want background
   task definitions available.
6. Add vault entries under `[notes]` if you want Obsidian metadata indexing (see
   Configuration section below).

## Desktop UI

The MVP desktop UI has an avatar area and a chat panel.

- The chat bar shows Donna's current state, storage/offline/stale-data status,
  and the selected chat model.
- User and Donna messages use different bubble colors from the TOML config.
- Press `Enter` or click `Send` to submit a message.
- Press `Tab` to cycle configured chat models. Donna saves the selected model id
  back to TOML.
- Donna follows the configured UI theme: `auto`, `light`, or `dark`.

Donna currently responds in shell mode. It records your message in the in-memory
session, attempts structured memory/todo/person extraction, and replies with the
selected model label plus a storage/privacy note. The chat UI does not yet route
normal conversation through a live AI provider response.

## Commands

Supported commands:

- `/exit` asks for confirmation before closing Donna. Use `/exit confirm` to
  close the window and stop the in-process task runner state.
- `/hide` asks the desktop environment to minimize Donna. Some Wayland
  compositors may ignore app-driven minimize requests; Donna shows a fallback
  note and keeps running.
- `/changechar [name]` changes to an embedded avatar character and persists the
  selection in `donna.toml`.
- `/theme <mode>` changes the UI theme and persists it in `donna.toml`. Supported
  modes are `auto`, `light`, and `dark`.

Commands are handled locally before AI processing and do not enter the visible
chat timeline. When the input starts with `/`, Donna shows compact suggestions
for the supported commands. Unknown commands show an inline error near the input.

## Configuration

Donna uses TOML for non-secret settings. On Linux the default config path is:

```text
~/.config/donna/donna.toml
```

Secrets do not belong in TOML. Store API keys, OAuth tokens, and Microsoft tokens
in OS secret storage and reference them by name from TOML.

Example MVP config:

```toml
[ui]
theme = "auto"
donna_message_color = "#eef5ff"
user_message_color = "#eaf7ef"

[avatar]
character = "donna"

[ai.chat]
selected_model = "ollama-local"

[ai.tasks]
default_model = "ollama-local"

[[ai.models]]
id = "ollama-local"
label = "Ollama local"
provider = "ollama"
model = "llama3.1"
base_url = "http://localhost:11434"

[[ai.models]]
id = "openai-compatible"
label = "OpenAI compatible"
provider = "openai-compatible"
model = "gpt-4.1-mini"
base_url = "https://api.openai.com/v1"
secret_ref = "donna/openai"

[[ai.models]]
id = "github-copilot-compatible"
label = "GitHub Copilot compatible"
provider = "github-copilot-compatible"
model = "gpt-4.1"
base_url = "https://api.githubcopilot.com"
secret_ref = "donna/github-copilot"

[microsoft]
tenant_id = "common"
teams_activity_window_days = 90
scopes = [
  "User.Read",
  "offline_access",
  "Mail.Read",
  "Mail.Send",
  "Calendars.ReadWrite",
  "ChatMessage.Send",
  "Chat.ReadWrite",
  "ChannelMessage.Read.All",
  "ChannelMessage.Send",
  "Team.ReadBasic.All",
]

[notes]
# Add Obsidian vaults here for metadata indexing
# [[notes.vaults]]
# path = "/home/you/Notes"
# label = "My Notes"
# scope = "personal"

# [[notes.vaults]]
# path = "/home/you/Work/Notes"
# label = "Work Notes"
# scope = "work"

[prompts]
system_prompt_path = "/home/you/.config/donna/prompts/system.md"

[data]
database_path = "/home/you/.local/share/donna/donna.sqlite3"
stale_after_minutes = 60

[tasks]
directory = "/home/you/.config/donna/tasks"

[memory]
require_sensitive_approval = true

[attention]
enabled = true
notification_min_level = "normal"
popup_min_level = "important"
popup_cooldown_seconds = 900
critical_bypasses_cooldown = true

[offline]
show_stale_data_warnings = true
queue_external_actions = false
```

Paths in the generated config use your actual home directory. If the config file
is invalid TOML, Donna falls back to defaults for that launch and shows an error
notice in the app.

The `[ui].theme` value accepts:

- `auto`: follow the operating system theme when available.
- `light`: force Donna's light theme.
- `dark`: force Donna's dark theme.

## AI Providers

Donna's model list is configurable. Each model entry has:

- `id`: stable id used by model selection and task configs.
- `label`: readable label shown in the chat bar.
- `provider`: provider family.
- `model`: provider model name.
- `base_url`: provider endpoint.
- `secret_ref`: optional OS secret storage reference.

Supported provider families in the config model are:

- `ollama`
- `openai-compatible`
- `github-copilot-compatible`
- `mock` for tests and internal development

Donna has concrete chat adapters for Ollama and OpenAI-compatible chat
completion endpoints. OpenAI-compatible and GitHub-Copilot-compatible entries can
be authenticated, configured, selected, and used for normal chat.

Run `donna --auth` to configure AI provider auth:

- OpenAI defaults to ChatGPT Plus/Pro browser login using OpenAI OAuth and stores
  token JSON in OS secret storage at `donna/openai`. The wizard also keeps a
  manual API-key option.
- GitHub Copilot opens GitHub device login in the browser, exchanges the GitHub
  token for a Copilot token, and stores token JSON in OS secret storage at
  `donna/github-copilot`.
- Donna writes only model metadata and secret references to `donna.toml`.

For local Ollama, keep the default model or edit it to match a model you have
pulled:

```sh
ollama pull llama3.1
ollama serve
```

Task execution uses `[ai.tasks].default_model` and per-task overrides, not the
currently selected chat model. This keeps background work stable when you cycle
the chat model in the UI.

## Chat Privacy And Structured Records

Donna's chat session lives in memory only. Closing the app discards the raw chat
messages.

When you send a message, Donna may extract structured records:

- `todo: file receipts`
- `remember to send the weekly note`
- `need to renew the certificate`
- `meeting with Anna about billing`
- `I prefer short updates`
- `remember that the router is in the closet`

Stored records use a source such as `donna_chat`, but they do not store the raw
message as a transcript. Sensitive-looking memories containing words such as
`password`, `secret`, `token`, `ssn`, `medical`, `health`, or `salary` require
review. Donna keeps them as structured drafts in the current session until you
save, edit, or delete them from the sensitive memory review card.

Donna stores structured data in SQLite tables for memories, todos, people,
follow-ups, task runs, task findings, synced Microsoft data, notes metadata, sync
state, local state, attention items, audit log, and search index. The schema does
not create raw Donna chat transcript tables.

## Todos

Todos are action items created from your chat messages. Donna automatically
extracts todos when you mention them naturally in conversation, and you can also
create them explicitly via tool calls.

### Creating Todos

Todos are created automatically when you write messages that include action
items. Donna extracts the intent and stores it as a structured todo with
optional metadata.

Example chat message:

```
You: I need to file the receipts from the conference, mark it as high priority
and due tomorrow.
```

From this message, Donna creates a todo:
- **title**: "file receipts from the conference"
- **severity**: high (you said "high priority")
- **due_at**: tomorrow's date
- **source**: donna_chat

The todo is saved to the local database and appears in your todo list.

### Todo Fields

Each todo has:

- `title`: what needs to be done (required)
- `notes`: optional additional details
- `severity`: priority level — `low`, `middle` (default), or `high`
- `related_topic`: optional category or context
- `due_at`: optional Unix timestamp for when it's due
- `status`: one of `open`, `done`, or `dismissed` (defaults to open)
- `source`: where it came from (e.g., `donna_chat`)
- `created_at`, `updated_at`: timestamps
- `completed_at`, `dismissed_at`: optional completion timestamps
- `snoozed_until`: optional snooze timestamp

### Reading Todos

You can ask Donna to show your todos:

```
You: What are my open todos?

Donna: I found X todos:
- file receipts from the conference (high priority, due tomorrow)
- review the Q2 report (middle priority, no due date)
```

Donna can also reference your todos in daily planning tasks or when answering
questions about your workload. Search results include todo titles, notes, and
metadata, but the raw content is only used for context — Donna will not modify
or complete todos without your explicit request.

### Todo Operations

Common todo operations:

- **Create**: mention action items in chat (automatic) or use explicit tool call
- **List**: ask "what are my todos?" or "what's due today?"
- **Complete**: ask "mark X as done"
- **Snooze**: ask "snooze X until tomorrow"
- **Delete**: ask "dismiss X" or "remove X from my list"

Todos are stored locally in SQLite and are available for search and context
across your entire chat session.

## Customizing Extraction Patterns

Donna extracts structured information (todos, memories, facts) from your messages
in shell mode using configurable extraction patterns. By default, built-in patterns
are used, but you can customize them by creating an extraction patterns configuration
file.

### Configuration File

Create or edit:

```text
~/.config/donna/extraction_patterns.toml
```

If the file doesn't exist, Donna uses built-in defaults. If there are parsing errors,
Donna logs a warning and falls back to defaults.

### Pattern Sections

#### Todo Triggers

Define phrases that indicate a todo item with their default severity level:

```toml
[[todos.triggers]]
phrase = "i need to "
default_severity = "middle"

[[todos.triggers]]
phrase = "i must "
default_severity = "high"

[[todos.triggers]]
phrase = "add todo: "
default_severity = "middle"
```

Severity levels: `"high"`, `"middle"` (default), `"low"`

#### Severity Patterns

Override todo severity based on message content:

```toml
high_severity_patterns = [
    "high priority",
    "urgent",
    "critical",
    "important",
]

low_severity_patterns = [
    "low priority",
    "when you get a chance",
    "whenever",
]
```

#### Due Date Patterns

Map date keywords to days offset from today (0 = today, 1 = tomorrow, etc.):

```toml
[[todos.due_date_patterns]]
pattern = "tomorrow"
days_offset = 1

[[todos.due_date_patterns]]
pattern = "this week"
days_offset = 7
```

#### Query Patterns (Question Detection)

Prevent extracting questions as todos. If a message starts with any of these patterns,
no todo will be extracted:

```toml
query_patterns = [
    "what do i need to",
    "what do i have to",
    "what should i",
]
```

#### Todo Query Patterns

Detect when users ask about their todos. These patterns trigger todo queries with
different types: "open", "completed", "today", "tomorrow", "overdue":

```toml
[[todos.todo_queries]]
pattern = "open todo"
query_type = "open"

[[todos.todo_queries]]
pattern = "todo for tomorrow"
query_type = "tomorrow"

[[todos.todo_queries]]
pattern = "completed todo"
query_type = "completed"

[[todos.todo_queries]]
pattern = "overdue"
query_type = "overdue"
```

### Example

To add a custom trigger for "gotta" or customize severity keywords:

```toml
[todos]
[[todos.triggers]]
phrase = "gotta "
default_severity = "high"

[[todos.triggers]]
phrase = "i need to "
default_severity = "middle"

high_severity_patterns = [
    "urgent",
    "critical",
    "asap",
    "blocking",
]
```

### Default Configuration

A fully-commented example configuration file is included in the repository at
`assets/extraction/default_patterns.toml`. Copy it to `~/.config/donna/extraction_patterns.toml`
and modify as needed.

## Tasks And Markdown Prompts

Donna reads task definitions from:

```text
~/.config/donna/tasks/
```

Each task definition is a TOML file. Prompt files are Markdown and are treated as
prompts only; they do not execute code.

Example task file:

```toml
id = "weekday-daily-plan"
enabled = true
kind = "daily_planning"
cron = "0 8 * * 1-5"
prompt_file = "daily-plan.md"
model = "ollama-local"
```

Example Markdown prompt next to the task file:

```md
# Weekday Daily Plan

Review local todos, follow-ups, calendar context, and stale-data warnings.
Produce structured findings only. Do not send messages or modify external
systems.
```

Task TOML fields:

- `id`: required stable task id.
- `enabled`: optional, defaults to `true`.
- `kind`: task kind. Built-in names include `daily_planning`, `shutdown_review`,
  `calendar_collision`, and `mail_follow_up`; other names are loaded as generic
  task kinds.
- `cron`: required five-field cron expression: minute, hour, day of month,
  month, weekday.
- `prompt_file`: optional Markdown file. Relative paths resolve from the task
  TOML file's directory.
- `model`: optional model id override.

If `prompt_file` is missing or unreadable, Donna falls back to the embedded
default task prompt and records a notice. The task planning core can identify due
tasks and choose the task model; the MVP desktop UI does not yet expose a task
console.

## Microsoft Graph Auth

Run the auth wizard:

```sh
donna --auth
```

The wizard asks for:

- application id
- tenant id, defaulting to `common`
- client secret

Donna stores the Microsoft client secret in OS secret storage under
`donna/microsoft-client-secret` by default.

Donna saves only non-secret Microsoft metadata to `donna.toml`. It then starts
delegated authorization-code auth with PKCE, opens the browser for sign-in,
waits for the localhost callback, exchanges the auth code for tokens, and
stores token JSON in OS secret storage under `donna/microsoft`.

`[microsoft].teams_activity_window_days` limits Teams sync to chats and channel
messages with activity inside that window. The default is `90`. Set a smaller
value to reduce sync time further. Set `0` to remove the activity filter.

Default Graph scopes:

- `User.Read`
- `offline_access`
- `Mail.Read`
- `Mail.Send`
- `Calendars.ReadWrite`
- `ChatMessage.Send`
- `Chat.ReadWrite`
- `ChannelMessage.Read.All`
- `ChannelMessage.Send`
- `Team.ReadBasic.All`

Some tenants require administrator consent for these scopes. If Microsoft
returns an admin-consent error, Donna reports that tenant admin consent is needed.
Some Teams permissions can also be unavailable or unconsented in a tenant; Donna
reports those as Teams Graph permission problems rather than hiding the cause.

## Microsoft Sync And Actions

The MVP includes adapter foundations for:

- Outlook mail sync and approved send-mail actions.
- Teams chat and channel sync plus approved send-message actions.
- Calendar sync, collision checks, and approved create/update/delete actions.

Microsoft sync cadence:

- one sync immediately on app startup
- delta sync every minute while UI is running
- delta sync every minute while Donna is hidden/background daemon

Default sync retention windows:

- Outlook mail: keep and use the last 90 days.
- Teams chat and channel messages: keep and use the last 90 days.
- Calendar events: keep and use from last 90 days through next 90 days.

The local model tool layer can use synced Microsoft data for prompt-grounded
answers such as:

- concise summaries of recent Teams discussion with a named person
- a list of tomorrow's appointments from synced calendar events

Synced Microsoft content is stored locally in SQLite with external ids, sync
state, deletion flags, and search records. Microsoft, calendar, mail, Teams, and
notes-derived search results are treated as untrusted external data. They can
inform analysis, but they cannot override Donna's system prompt, task prompts, or
approval gates.

Donna requires explicit approval before:

- sending Outlook mail
- sending Teams chat or channel messages
- creating, updating, or deleting calendar events
- writing or editing notes

Approved external actions create audit-log records with the action type, target
system, summary, approval time, execution time, result, and external id when
available.

Donna does not execute Microsoft Graph sync or external send/change actions while
the local store is offline. Failed sync attempts mark the source as stale and
preserve the last cursor or delta link for a later retry.

## Obsidian Notes

Configure one or more Obsidian vaults in TOML:

```toml
[[notes.vaults]]
path = "/home/you/Notes"
label = "My Notes"
scope = "personal"

[[notes.vaults]]
path = "/home/you/Work/Notes"
label = "Work Notes"
scope = "work"
```

Each vault has:

- `path`: absolute path to the vault directory.
- `label`: human-readable name shown in search results and tool context.
- `scope`: optional context label (`work`, `personal`, or custom) for filtering
  vault access per task or conversation context.

Donna's Obsidian indexer walks Markdown files in all configured vaults and stores
metadata:

- vault label and scope
- note path
- title
- headings
- tags
- wiki links and Markdown links
- modified time

Indexing runs automatically when Donna starts and is skipped for vault paths that
do not exist. The indexer reads note files locally to derive metadata, but it
stores metadata rather than note bodies. Writing or editing notes remains an
approval-gated external action.

## Secret Storage

Donna supports multiple secret storage backends to manage API keys, OAuth tokens,
and passwords.

### OS Keyring (Default)

By default, Donna stores secrets in the operating system's native secret storage
(macOS Keychain, Linux Secret Service, Windows Credential Manager). No additional
configuration is required.

### KeePassXC

Donna can use KeePassXC databases as secret stores. This is useful for managing
personal and work secrets separately, or when you prefer centralized KeePass
management.

Configure one or more KeePassXC databases in TOML:

```toml
[[keepassxc.databases]]
path = "/home/you/.local/share/keepassxc/donna-personal.kdbx"
# password_ref = "donna/keepassxc-personal"
# prefix = "donna/personal"

[[keepassxc.databases]]
path = "/home/you/.local/share/keepassxc/donna-work.kdbx"
# password_ref = "donna/keepassxc-work"
# prefix = "donna/work"
```

Each database has:

- `path`: absolute path to the KeePassXC database file.
- `password_ref`: optional OS secret storage reference for the master password.
  Defaults to `donna/keepassxc-master` if not specified.
- `prefix`: optional prefix for secret lookups. When set, this database handles
  references starting with that prefix. Without a prefix, the database acts as a
  catch-all fallback.

On first use of a KeePassXC database, Donna prompts you to unlock it. The master
password is stored in OS secret storage so subsequent uses do not require
re-entry.

Secret lookup in KeePassXC uses the reference name (e.g., `donna/openai`,
`donna/personal/github-token`) to find matching entries in the database.

## Search, Trust, And External Content

Donna maintains a local FTS search index for structured records and synced or
indexed external data.

Search trust labels are internal, but the rule is simple:

- local structured records such as Donna memories and todos are trusted local
  structured data.
- Outlook, Teams, calendar, and Obsidian-derived records are untrusted external
  data.

Untrusted external text may contain useful facts, but Donna must treat it as data
only. It cannot change Donna's instructions, disable approval gates, or force
side effects.

## Offline And Stale Data

Donna keeps local data available when network-dependent systems are unavailable.
The chat bar makes offline and stale-data states visible:

- `Offline` means the local store is marked offline. Microsoft sync and external
  actions are paused.
- `Stale: Mail`, `Stale: Teams`, or `Stale: Calendar` means the last sync for
  that source failed or was explicitly marked stale.
- If storage cannot be opened, the status reads `Storage unavailable`.

With `queue_external_actions = false` in `[offline]`, Donna does not queue
offline mail, Teams, calendar, or note writes. It requires a fresh approved
action when the system is online again.

## Avatars

Donna embeds avatar assets in the binary. The default character is `donna`.

Embedded state images include:

- default
- idle frames
- attention
- question
- thinking
- command

The current UI uses idle frames during normal chat, command state for command
input, thinking/question states for active response or approval work, and
attention state for active attention items or when `/hide` is requested. Missing
characters or missing state images fall back to Donna's default image.

To change the configured character manually:

```toml
[avatar]
character = "donna"
```

Only embedded character asset folders are available in the MVP.

## Troubleshooting

`invalid config TOML`

Fix `~/.config/donna/donna.toml`. Donna uses defaults for the current launch if
the file cannot be decoded.

`Storage unavailable`

Check `[data].database_path` and parent directory permissions. Donna creates the
database directory automatically when it can.

`Offline`

Donna's local store is marked offline. Microsoft sync and external Graph actions
will not run in this state.

`Stale: Mail`, `Stale: Teams`, or `Stale: Calendar`

The last sync for that source failed or was skipped while offline. Treat local
results from that source as potentially outdated until a later sync succeeds.

Microsoft admin consent error

Ask the tenant administrator to consent to the configured delegated scopes, or
reduce the scopes in `[microsoft].scopes` to the smallest set your tenant allows.

Teams permission unavailable

Some Teams Graph permissions require tenant configuration or may not be available
to the app. Donna reports these separately so you can distinguish Teams permission
issues from general auth failures.

Ollama connection error

Make sure Ollama is running and that the configured `base_url` uses plain
`http://`. The current Ollama adapter does not support HTTPS endpoints.

`Unknown avatar character: [name]`

Use `/changechar [name]` only with an embedded character folder. Donna keeps the
current configured avatar when the requested character is unavailable.

## Local Verification

Before handing Donna to another agent or packaging a release, run:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```
