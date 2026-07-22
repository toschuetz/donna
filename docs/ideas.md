# Ideas

## Priority Scale

Each idea is rated on two dimensions:

| Field | Scale | Meaning |
|---|---|---|
| **Impact** | 1–5 | How much value it adds for daily use |
| **Effort** | 1–5 | Implementation complexity (1 = quick, 5 = large) |
| **Status** | ❌ / 🟡 / ✅ | Not started / Partial / Done |

Quick wins: high impact, low effort. Long-term investments: high impact, high effort.

---

## Implementation Status

| Idea | Impact | Effort | Status | Notes |
|---|---|---|---|---|
| Multi-stage / cascaded routing | 2 | 4 | ❌ | Routed model can itself re-route; high latency cost, probably overkill for single-user |
| Pure-routing mode (`routing_only = true`) | 4 | 2 | ❌ | Router always routes, never answers directly; enables smaller router models |
| Model `use_for` tags | 4 | 2 | ❌ | Declarative per-model routing hints; aligns with llmfit taxonomy |
| Routing via external providers | 4 | 3 | ❌ | Router itself currently Ollama-only; targets already support any provider |
| Text selection in chat window | 5 | 2 | ❌ | Dragging moves window instead of selecting text |
| Show model loading state | 4 | 2 | ❌ | No feedback when model is loading (30–120s wait) |
| `/models` command (list + unload) | 4 | 2 | ❌ | No way to inspect or free loaded Ollama models from within donna |
| Show active model in chat | 3 | 1 | ❌ | User cannot tell which model answered |
| Self-awareness via config injection | 5 | 2 | ❌ | Model has no knowledge of running instance; hallucinates connectors and app identity |
| `/config` command (connectors + models) | 5 | 3 | ❌ | Only `/hide`, `/exit`, `/changechar`, `/theme`, `/task`, `/forget` exist |
| Permission system | 5 | 3 | ❌ | Only `require_sensitive_approval = true/false` exists |
| Personal / business scope separation | 4 | 3 | 🟡 | `VaultConfig.scope` field exists but never read or enforced |
| Avatar personalisation | 3 | 2 | ❌ | Only built-in characters via `/changechar` |
| Model selection / download via llmfit | 4 | 3 | ❌ | Models are static TOML entries; no task-driven suggestion flow |
| IMAP email integration | 4 | 3 | ❌ | Only Microsoft Graph Outlook, single-tenant only |
| Multi-account Microsoft support | 4 | 4 | ❌ | Single `MicrosoftConfig` / one tenant |
| Messaging connectors (Telegram, WhatsApp) | 3 | 4 | ❌ | Only Microsoft Teams exists |
| Request classification dimensions | 4 | 3 | ❌ | Router only classifies simple vs. complex |
| Context complexity indicator | 4 | 2 | ❌ | No token counting or complexity heuristic |
| SQLite routing statistics schema | 3 | 3 | ❌ | No conversations/requests/execution/feedback tables |
| Session-level evaluation / feedback | 3 | 3 | ❌ | No session rating or regeneration tracking |
| Learning recommendation system | 5 | 5 | ❌ | Routing is purely prompt-based |

---

## Text Selection in Chat Window

**Impact: 5 — Effort: 2**

Currently dragging in the chat area moves the window instead of selecting text.
This makes it impossible to copy responses. Fix: distinguish between drag-to-move
(on background/avatar area) and drag-to-select (on message bubbles). Message
bubble areas should capture pointer events for text selection; only the
background chrome should remain movable.

## Show Model Loading State

**Impact: 4 — Effort: 2**

When a request is routed to a model that is not yet loaded in Ollama, the
response can take 30–120 seconds before the first token appears. During this
time the UI shows only "..." with no indication of progress.

Improvements:
- Detect when the target model is not currently loaded (`/api/ps`)
- Show a loading indicator in the chat bubble: e.g. "Loading qwen2.5:14b…"
- Optionally show estimated wait time based on model size
- Update the status bar to reflect the loading state
- Once the model is ready, transition smoothly into the streaming response

## Multi-Stage / Cascaded Routing

**Impact: 2 — Effort: 4**

The current routing pipeline is single-stage: router classifies → target model answers.
In principle a routed model could itself emit `{"route": "..."}` to delegate further,
enabling a cascade like: router → sub-specialist → answer.

Why it's probably not worth it for donna:
- Each routing hop adds a full LLM call (200–800 ms) before the user sees anything.
- Routing errors compound across stages — two 90%-reliable routers give 81% overall.
- All current use cases are covered by one stage (general vs. coder).

**Better alternative**: use `use_for` tags (see below) to give the single router
clearer, structured signal — same precision improvement without the latency cost.

If cascaded routing ever becomes necessary (e.g. a "research" tier that fan-outs
to multiple specialists), it would require `app.rs` to run `parse_router_response`
on each model's output and guard against routing loops with a hop counter.

## Pure-Routing Mode for Small Router Models

**Impact: 4 — Effort: 2**

Currently the router can either answer directly or route. For very small models
(0.5b–1.5b) the direct-answer quality is poor, and the model tends to hallucinate
or give shallow answers. A `routing_only = true` flag on the router model would
disable direct answering entirely — the router always routes, never responds.

```toml
[[ai.models]]
id = "ollama-router"
routing_model = true
routing_only = true   # never answer directly, always route
model = "qwen2.5:0.5b"
```

This allows using an even smaller, faster router (0.5b) without the risk of it
producing bad direct answers. The tradeoff is that simple greetings and factual
questions also get forwarded to a full model — acceptable if the general model
loads quickly or is already in RAM.

**Relation to statistical routing:** Compatible. The pure-routing mode only
affects the direct-answer path. Statistical routing would still use the router's
classification output to pick the best model — the difference is that "answer
directly" is simply removed as an option.

## Model `use_for` Tags — Declarative Routing Hints

**Impact: 4 — Effort: 2**

Add a `use_for` field to model config entries (similar to llmfit) to declare
what a model is best suited for. The router uses these tags to make better
decisions without relying solely on the free-text description.

```toml
[[ai.models]]
id = "ollama-coder"
model = "qwen2.5-coder:14b"
use_for = ["coding", "code-review", "debugging", "technical-analysis"]

[[ai.models]]
id = "ollama-local"
model = "qwen2.5:14b"
use_for = ["reasoning", "analysis", "planning", "documents", "general"]

[[ai.models]]
id = "ollama-router"
model = "qwen2.5:1.5b"
routing_model = true
use_for = ["routing"]
```

The routing prompt would then list tags instead of free-text descriptions,
giving the small router model clearer, more structured signal. Also enables
the statistical routing system and llmfit integration to use the same taxonomy.

## Routing via External Providers

**Impact: 4 — Effort: 3**

Currently the router must be an Ollama model (`UnsupportedProvider` error for
any other family). Routing targets can already be OpenAI-compatible or
GitHub Copilot-compatible models — but the router itself cannot be.

Two extensions worth considering:

**1. External router model** — allow the routing model to be any provider
(OpenAI, Copilot, etc.), not just Ollama. Useful if a fast cloud model is
preferred for classification.

**2. External models as routing targets** — already partially supported
(non-Ollama models appear in `routable_models()`), but auth-filtering
(`with_available_models`) correctly excludes them when no secret is present.
The flow works end-to-end as long as auth is configured.

Current state: routing targets can be any provider; the router itself must be
Ollama. Removing that restriction is a one-line change in `mod.rs` but requires
ensuring streaming and response parsing work for the chosen provider family.

## /models Command — Inspect and Manage Loaded Ollama Models

**Impact: 4 — Effort: 2**

Add a `/models` command that shows which models are currently loaded in Ollama's
RAM and allows manual unloading.

Proposed output:
```
Loaded models:
  qwen2.5:1.5b   928 MB   GPU 100%   forever
  qwen2.5:14b    9.0 GB   GPU  80%   until 21:30
Type /models unload <id> to free RAM.
```

Sub-commands:
- `/models` — list currently loaded models with size, processor, and keep-alive
- `/models unload <model-id>` — unload a specific model (`keep_alive: 0` via API)
- `/models unload all` — unload all non-router models to free RAM

Useful when switching tasks (e.g. after a coding session, unload the coder model
to reclaim RAM for other apps).

## Show Active Model in Chat

**Impact: 3 — Effort: 1**

Display which model is currently handling a response — either inline in the
chat bubble (e.g. a small label "via qwen2.5-coder:14b") or in the status bar.
Especially useful when routing is active and the user cannot tell which model
answered. Could also show router decision reasoning on demand (e.g. `/why`).

## Self-Awareness via Config Injection

**Impact: 5 — Effort: 2**

Currently donna's models have no knowledge of the running instance. This causes
two failure modes:

1. **Wrong app identity** — the model does not know it is donna. Without context
   it defaults to generic LLM behaviour ("I am Claude / an AI assistant / an IBM
   tool") or hallucinates an entirely unrelated product.
2. **Wrong connector list** — when asked "which connectors do you support?", the
   model cannot answer correctly because it does not know which connectors are
   configured and authenticated in the current instance. It invents an answer
   instead.

Both problems are caused by the same root issue: the system prompt does not
reflect the current runtime configuration.

### Proposed fix

Inject a self-description block into the system prompt at startup, derived
directly from `donna.toml` and runtime state:

```
You are donna, a personal AI assistant running locally on this machine.

Active connectors:
- Microsoft Outlook (read mail, send with approval)
- Microsoft Teams (read messages, send with approval)
- Microsoft Calendar (read, create/delete with approval)
- Notes (2 vaults: personal, work)
- KeePassXC (2 databases: personal.kdbx, work.kdbx)
- Secrets: KeePassXC

AI models available:
- ollama-router (qwen2.5:1.5b) — routing only
- ollama-local (qwen2.5:14b) — general reasoning
- ollama-coder (qwen2.5-coder:14b) — coding, debugging

You do not have access to: IMAP, Telegram, WhatsApp, GitHub.
```

The block is generated once at startup from:
- Which connector sections exist in `donna.toml`
- Which connectors passed authentication at startup
- The `[[ai.models]]` list (excluding routing-only entries from the user-visible list)
- Optionally: the character name from `donna.toml`

### Relation to `/config` command

A `/config` command would let the user change configuration interactively.
Self-awareness is the complementary read path: donna reflects what is already
configured rather than guiding the user to change it. Both draw from the same
config data — self-awareness is the lower-effort prerequisite.

### Edge cases

- Connectors that are configured but not authenticated should be listed as
  unavailable: "Microsoft Outlook (not authenticated — run `donna --auth`)".
- The injected block should be kept short to avoid consuming context tokens.
  One line per connector, one line per model.

---

## /config Command for Connectors and Models

**Impact: 5 — Effort: 3**

Add a `/config` command to the chat UI that guides the user through configuring
connectors and AI models interactively — KeePassXC database paths, Microsoft
tenant and scopes, IMAP credentials, note vault paths, AI model endpoints and
secrets, router model selection, etc. Currently these require manual TOML editing
or `donna --auth`. A `/config` wizard would lower the barrier and make
reconfiguration discoverable.

## Permission System

**Impact: 5 — Effort: 3**

Donna already requires explicit approval before sending mail, Teams messages, or
modifying calendar entries. A more structured permission system would make this
consistent and user-configurable.

Proposed layers:

**Action permissions** — per connector and action type, one of:
- `allow` — execute silently
- `confirm` — show approval dialog before executing
- `deny` — block entirely

Example config:
```toml
[permissions.outlook]
send_mail = "confirm"
read_mail = "allow"

[permissions.teams]
send_message = "confirm"
read_messages = "allow"

[permissions.calendar]
create = "confirm"
delete = "confirm"
read = "allow"

[permissions.notes]
write = "confirm"
read = "allow"
```

**Scope permissions** — restrict connectors to personal or business context:
```toml
[permissions.outlook]
scope = "business"
```

**Time-based rules** — optionally limit disruptive actions to certain hours:
```toml
[permissions.teams]
send_message = "confirm"
allow_hours = "08:00-20:00"
```

This replaces the current boolean `require_sensitive_approval` with a
fine-grained, per-connector model.

## Personal / Business Separation

**Impact: 4 — Effort: 3**

Introduce a first-class personal/business context distinction. The multi-vault
notes feature already supports `scope = "personal"` and `scope = "work"` per
vault. This concept could be extended across all connectors and memory:

- Separate KeePassXC databases per context (already supported via multiple databases)
- Filter Microsoft data (mail, calendar, Teams) as business-scoped by default
- Tag memories, todos, and people with a scope
- Allow the user to switch active context or query across both

## Multi-Account Microsoft Support

**Impact: 4 — Effort: 4**

The existing Microsoft Graph connector supports a single tenant. The user has
both a business and a personal Microsoft account. Multi-account support would
require two separate OAuth sessions and separate sync state per account.

This is a prerequisite for meaningful personal/business scope separation on the
Microsoft side.

## Avatar Personalisation

**Impact: 3 — Effort: 2**

Expand avatar selection beyond the current `/changechar` command:

- More characters to choose from — both male and female options
- User-supplied images (custom avatar path in `donna.toml`)
- Display name configurable ("Donna", "Max", custom name)
- Name used consistently in system prompt and UI greetings

## Model Selection and Download via llmfit

**Impact: 4 — Effort: 3**

Integrate llmfit (or a similar tool) to support task-driven model suggestion,
selection, download, and registration — without leaving the app.

### Task-driven suggestion flow

When the user describes what they want to do, donna suggests a suitable model:

> User: "I want to analyse long PDF contracts"
> Donna: "For document analysis on your hardware (64 GB RAM, M1 Max) I'd suggest:
>   1. qwen2.5:32b — strong reasoning, 20 GB
>   2. mistral-small:22b — fast, good at extraction, 14 GB
>   3. llama3.1:8b — lightweight, already available locally
> Download and add to config? [1/2/3/skip]"

After selection:
- Pull the model via Ollama API
- Add a new `[[ai.models]]` entry to `donna.toml`
- Optionally set it as the default for the relevant task type

### Additional entry points

- `/models add` — browse and add models interactively
- `/config` model section — guided model setup including suggestion
- Automatic suggestion when routing fails because no model fits the request

### Hardware awareness

Use system RAM and GPU info to filter out models that would not fit in memory,
and rank suggestions by fit (quality vs. footprint tradeoff).

## IMAP Email Integration

**Impact: 4 — Effort: 3**

Add an IMAP connector alongside the existing Microsoft Graph mail integration.
This would cover personal email accounts not covered by Microsoft Graph.
Relevant scope: read-only sync of recent messages, sender/subject indexing for
context, and approved-action send support.

## Messaging Client Connectors

**Impact: 3 — Effort: 4**

Add read and approved-action-send connectors for additional messaging platforms
where feasible:

- **Telegram** — official Bot API; well-documented, straightforward to integrate
- **WhatsApp** — via WhatsApp Business API or an unofficial bridge (e.g. whatsmeow)

Scope per connector: message sync for context, send with explicit user approval,
consistent with the existing Teams/mail adapter pattern.

---

## Adaptive LLM Router with Learning Model Selection

**Impact: 5 — Effort: 5**

### Vision

Donna should evolve from a static model router into a self-optimising personal
assistant that learns from its own usage data and makes model decisions
individually, data-driven, and adaptively.

### Request Classification

**Impact: 4 — Effort: 3**

Each request can be profiled along these dimensions to inform routing and
build up statistics:

- Reasoning, coding, mathematics, creativity
- Factual knowledge, document analysis
- Context requirement, precision, tool need
- Difficulty, expected response length, confidence

### Context Complexity Indicator

**Impact: 4 — Effort: 2**

A heuristic traffic-light signal to warn when a conversation is outgrowing
its context window:

- 🟢 Safe
- 🟡 Elevated complexity
- 🟠 Compaction recommended
- 🔴 New chat recommended

Based on: conversation complexity, number of parallel topics, risk of
information loss.

### SQLite Schema for Routing Statistics

**Impact: 3 — Effort: 3**

Extend the existing SQLite store with routing telemetry:

```
conversations  — id, title, topic, start_time, end_time, user_rating
requests       — id, conversation_id, timestamp, prompt, response,
                 router_model, selected_model,
                 reasoning, coding, creativity, math, context,
                 precision, difficulty, confidence
execution      — request_id, latency_ms, input_tokens, output_tokens,
                 context_size, memory_usage, compacted, cost
feedback       — request_id, accepted, regenerated, edited,
                 manual_model_change, rating
```

Additional flags: `has_code`, `has_json`, `has_pdf`, `has_image`, `has_url`,
`has_tables`, `conversation_length`, `previous_messages`, `estimated_context`,
`temperature`, `thinking_enabled`.

### Session-Level Evaluation

**Impact: 3 — Effort: 3**

Evaluate complete sessions, not just individual responses:

- Number of messages, model switches, corrections, regenerations
- Total duration, final rating

This reveals which model holds context best over longer conversations.

### Learning Recommendation System

**Impact: 5 — Effort: 5**

Long-term goal: replace fixed routing rules with data-driven decisions.

Instead of `if reasoning > 8 → model X`, donna would evaluate historical data:

> "For 327 similar requests, model X achieved: highest rating, fewest
> regenerations, shortest processing time."

### Router Model Candidates

Suitable small models for the routing role:

- Qwen3 4B Instruct
- Gemma 3 4B
- Llama 3.2 3B
- Phi-4 Mini

Currently using: `qwen2.5:1.5b`.

### Cost Awareness

Each additional heuristic costs input/output tokens. Keep diagnostics short
or trigger them only on demand.
