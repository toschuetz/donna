# Changes

## Integrated

### fix(ollama): replace streaming transport with raw TCP to avoid request conflicts

**Branch:** `fix/ollama-streaming-request-conflict`

Replaced reqwest-based Ollama streaming with a raw TCP transport. The previous
implementation caused request conflicts when multiple calls overlapped. Also
fixes chunked transfer encoding size lines leaking into parsed responses.

---

### feat(routing): add configurable model routing with structured JSON responses and registry validation

**Branch:** `feature/model-routing`

Introduced a model routing layer: a small local model classifies each request
and routes it to the best-fit target model. Supports structured JSON responses,
filters unavailable models before classification, validates route IDs against
the registry, and enforces exact model-id matching in the routing prompt.

---

### feat(connectors): add KeePassXC secret store with multi-database support

**Branch:** `feature/keepassxc-secret-store`

Added a KeePassXC connector as a secret store backend. Supports multiple
databases (e.g. personal and work) with per-database unlock and lookup.

---

### feat(vault): support multiple note vaults with scope labels

**Branch:** `feature/multi-vault-notes`

Extended the notes integration to support multiple Obsidian vaults. Each vault
has a path, human-readable label, and optional scope (`work`, `personal`).
Indexing walks all configured vaults independently.

---

### feat(autostart): add macOS autostart via LaunchAgents with router model preloading

**Branch:** `feature/macos-autostart`

Added a macOS LaunchAgent that starts donna on login. Includes a preload step
that warms the router model into Ollama RAM with `keep_alive=-1` so routing
is instant on first use.

---

## Upcoming

Unsorted backlog of ideas and improvements under consideration.

### UX

| Idea | Impact | Effort |
|------|--------|--------|
| Text selection in chat window | 5 | 2 |
| Show model loading state | 4 | 2 |
| `/models` command (list + unload) | 4 | 2 |
| Show active model in chat | 3 | 1 |
| Avatar personalisation | 3 | 2 |
| Context complexity indicator | 4 | 2 |

### Configuration and Identity

| Idea | Impact | Effort |
|------|--------|--------|
| Self-awareness via config injection | 5 | 2 |
| `/config` command (connectors + models) | 5 | 3 |
| Live config reload (restart-free `donna.toml` apply) | 4 | 3 |
| Permission system | 5 | 3 |
| Personal / business scope separation | 4 | 3 |

### Routing and Model Selection

| Idea | Impact | Effort |
|------|--------|--------|
| Pure-routing mode (`routing_only = true`) | 4 | 2 |
| Model `use_for` tags | 4 | 2 |
| Routing via external providers | 4 | 3 |
| Request classification dimensions | 4 | 3 |
| Model selection / download via llmfit | 4 | 3 |
| Multi-stage / cascaded routing | 2 | 4 |

### Connectors

| Idea | Impact | Effort |
|------|--------|--------|
| IMAP email integration | 4 | 3 |
| Multi-account Microsoft support | 4 | 4 |
| Messaging connectors (Telegram, WhatsApp) | 3 | 4 |

### Adaptive Learning Router

| Idea | Impact | Effort |
|------|--------|--------|
| SQLite routing statistics schema | 3 | 3 |
| Session-level evaluation / feedback | 3 | 3 |
| Learning recommendation system | 5 | 5 |
