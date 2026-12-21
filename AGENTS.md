# Chiroo — Agent Context

## Stack

- Frontend: Vue 3 + Vite, Nuxt UI + Tailwind CSS, Vercel AI SDK, vue-i18n
- Backend: Rust + Axum (Tokio), Diesel ORM, PostgreSQL
- Vite dev proxy: `localhost:5173/api/*` → `localhost:3000`

## API conventions

- JSON camelCase: `userId`, `createdAt`, `firstMessage`, `messageId`, `toolCallId`, `scenarioId`
- All dates are RFC 3339 strings

## OpenAPI spec

The API surface is documented in two OpenAPI 3.0 files, split strictly by
server (port):

- `openapi/public.yaml` — main server (`server.port`, default 3000): `GET /`
  and everything under `/api/*`, including the admin API
  (`/api/admin/*`) and the OpenAI-compatible API (`/api/openai/v1/*`).
- `openapi/internal.yaml` — internal API server
  (`internal_api.port`, default 3001): `/internal/api/*`.

**Mandatory requirement:** any change in a handler — new/removed/renamed
routes, HTTP methods, request/response schemas, query/path params, status
codes, or error shapes — MUST be accompanied by a synchronized update of the
corresponding OpenAPI file in the same change. Never ship a handler change
without updating `openapi/public.yaml` or `openapi/internal.yaml`.

Validate the specs with `npx @redocly/cli lint --config openapi/redocly.yaml
openapi/public.yaml openapi/internal.yaml` (lint config: `openapi/redocly.yaml`,
which disables rules that do not apply — e.g. `security-defined` for the
intentionally unauthenticated public/internal endpoints).

## Backend architecture (DDD)

```
handlers/  → HTTP layer, converts domain ↔ requests/responses/DTOs, no logic, only DTOs validations and service level calls
services/  → business logic, orchestrates repositories
infra/     → Diesel schema, repositories (SQL queries)
domain/    → domain models (DDD style), pure data types (Chat, ChatId, UserId, Vote, Scenario, Round, MessageId, ...)
utils/     → shared utilities (custom Axum extractors, crypto, text helpers)
```
`AppState` is the DI container holding all services.

## Configuration

Configuration uses the `config` crate (dependency renamed `appconfig` to avoid a
clash with `mod config`), deserialized directly into the runtime `Config` tree —
the only raw DTO is `RawBranding` (branding section, see below) — resolved from
three layers, lowest → highest precedence:

1. **Built-in defaults** — `server/config/default.yaml`, embedded via
   `include_str!`. This is the single source of truth for all non-secret
   defaults: never duplicate a default value in code.
2. **A config file** — passed with `-c` / `--config` (format from the extension).
3. **Environment variables** — `CHIROO_<SECTION>__<FIELD>` (`__` separates section
   from field, `_` stays inside a field), including anything in `server/.env`.

Flow (`src/config.rs`): `build_with_env` stacks the three layers and calls
`try_deserialize::<Config>()`. Because layer 1 always provides every default key,
fields with a default are concrete types (`String`, `u16`, `Duration`); only
genuinely optional keys (`qdrant.api_key`) are `Option` with `#[serde(default)]`.
A missing required key is a startup error
(`missing configuration field "<section>.<field>"`).

Custom (de)serialization is used only where serde can't express the logic:

- `de_db_key` — 32-byte length check → `Arc<SecretBox<[u8; KEY_LEN]>>`.
- `de_branding` — `RawBranding` → `BrandingConfig`; the only struct with a
  conversion, because it loads fonts/assets from disk and validates the palette
  (both-or-neither, hex).
- Secrets use `secrecy`'s native `Deserialize` (`SecretString`).
- `Duration` fields use `#[serde(with = "humantime_serde")]` (the serde impl for
  `std::time::Duration` only reads the `{secs, nanos}` struct form). Values are
  human-readable duration strings: `"30s"`, `"600s"`, `"5m"`, `"1h"`. A bare
  number is a startup error.

Derived values are computed getters, never stored fields
(`OidcConfig::redirect_uri`, `OidcConfig::secure_cookie`). The resolved `Config`
is held in a `OnceLock` (`load_config -> &'static Config`). The runtime
`Config`/sub-struct getters are the only surface the services, middleware and
clients touch — keep them stable.

Adding a setting = a field on the struct (+ `#[serde(rename)]` when the field
name differs from the config key) and, if it has a default, a line in
`default.yaml`.

- Env values arrive as plain strings; the `config` deserializer coerces them to
  the target type (numbers/bools parse from their string form). Do **not**
  enable `Environment::try_parsing` — it converts purely-numeric values in
  `String` fields to integers and breaks deserialization (e.g.
  `CHIROO_OPENAI__MODEL=7`). There is **no** `ignore_empty` — an empty string is
  meaningful (e.g. `CHIROO_BRANDING__LABEL=""`). Note: an empty string for a
  *required* field deserializes fine and fails later at use time (only the db
  key is validated).
- `Config` has `#[serde(deny_unknown_fields)]`, so an unknown top-level section
  (a typo like `CHIROO_SERVR__PORT`, or a stray `CHIROO_*` var from another
  service) is a startup error, not a silent default. The env source only ingests
  `CHIROO_*` keys, so unrelated vars (`PATH`, …) never reach the deserializer.
  Unknown keys *inside* a section are still ignored (the attribute is on
  `Config` only, not the sub-structs) — add it there too if a section must be
  strict.
- Secrets have no built-in value (secrets can't be in the embedded default);
  they come from the `-c` file or env. There are no cross-defaults:
  embedding/rerank endpoints must be set explicitly.

## Diesel / Database

- Always use `NOT NULL` unless the column is genuinely optional.
- Use `JSON` not `JSONB`.
- When raw SQL needs a column name as a *value* (e.g. a runtime-selected `ORDER BY`
  column the typed DSL can't express), take it from the Diesel schema via `Column::NAME`
  (`use diesel::prelude::Column;` → `users::username::NAME`), not a hand-written string
  literal — the schema is the source of truth, so a renamed column breaks the call site at
  compile time instead of at query runtime. Column names written inline in static SQL text
  (SELECT lists, fixed WHERE clauses) stay plain literals; interpolating `::NAME` there
  only hurts readability.

## Scenarios & rounds (domain + storage)

A chat turn is a `Scenario`; the user message is the first round. Domain types in `domain/models/scenario.rs`:

- `Scenario { id: ScenarioId, chat_id, name, status, rounds: Vec<Round>, usage: Option<TokenUsage>, created_at, updated_at }`
  - `status: Pending | Running | Completed | Failed`
  - `rounds[0]` is always the user message (`Message` with role `User`); `rounds[1..]` are assistant rounds.
- `Round { message: Message, sources: Vec<Source>, hidden: bool, usage: Option<TokenUsage> }`
  - The message role is NOT a separate storage column — it lives inside the `message` JSON.

Storage is normalized `scenarios` + `rounds` tables (NOT a JSON blob). The domain `Scenario` is read/written whole; `scenario_repository` encapsulates the two-table mapping:

- `scenarios`: `id, chat_id, name, status, token_usage (nullable JSON), created_at, updated_at`
- `rounds`: `id, scenario_id, idx, message JSON, sources JSON, hidden (bool), token_usage (nullable JSON), created_at`

Persistence strategy:
- `insert_scenario` — new turn (scenario row + `rounds[0]`).
- `insert_round` — one round at a time during generation (incremental, O(N)).
- `update_scenario` — full rewrite (delete + re-insert rounds) only at finalization / continue-start.
- `votes` are keyed by `(chat_id, scenario_id)` (composite primary key).

The assistant `UIMessage.id` is the **first assistant round's** `message.id` (`rounds[1]`); `scenario_id` is carried separately in `metadata.scenarioId` (for voting) and never used as a message id.

## SSE / AI SDK stream format

Wire format:
```
data: <JSON>\n\n
data: <JSON>\n\n
...
```

Backend returns `Content-Type: text/event-stream` via `axum::response::sse::Sse`.

Frontend pipeline:
```
ReadableStream → TextDecoderStream → EventSourceParserStream
  → JSON.parse → chunk schema validation → processUIMessageStream
```

The chunk-schema validation lives in the `ai` SDK package (`processUIMessageStream`,
used by `DefaultChatTransport`), not in `ui/src`. Since `ai` v7 the schemas are
`z.looseObject` (v6 used `z.strictObject`): **extra fields on known chunk types
are tolerated; unknown chunk types are still rejected.** The backend emits exactly
the schema fields, so stay strict on our side — but a future SDK field addition
will no longer break the stream.

`[DONE]` is optional. Stream ends when HTTP response body closes.

## SSE chunk registry

| Chunk | Key fields |
|-------|-----------|
| `start` | `messageId?`, `messageMetadata?` (carries `scenarioId`) |
| `finish` | `finishReason?` (`"stop"`, `"length"`, `"content-filter"`, `"tool-calls"`, `"error"`, `"interrupted"`, `"other"`) |
| `start-step` | (none) |
| `finish-step` | (none) |
| `text-start` / `text-delta` / `text-end` | `id`, `delta` |
| `reasoning-start` / `reasoning-delta` / `reasoning-end` | `id`, `delta` |
| `tool-input-start` | `toolCallId`, `toolName`, `title?`, `providerExecuted?` |
| `tool-input-delta` | `toolCallId`, `inputTextDelta` |
| `tool-input-available` | `toolCallId`, `toolName`, `input`, `providerExecuted?` |
| `tool-output-available` | `toolCallId`, `output`, `providerExecuted?` |
| `tool-output-error` | `toolCallId`, `errorText` |
| `source-url` | `sourceId`, `url`, `title?` |
| `source-document` | `sourceId`, `mediaType`, `title` |
| `file` | `url`, `mediaType` |
| `data-*` | `id?`, `data` (e.g. `data-chat-title`, `data-round`) |
| `error` | `errorText` |
| `abort` | `reason?` |

## Steps (start-step / finish-step)

- Step = one LLM invocation. Multiple steps = tool-call loop.
- `start-step` → pushes `{ type: "step-start" }` into `message.parts[]` (invisible boundary).
- `finish-step` → resets `activeTextParts`/`activeReasoningParts`, does NOT produce a part.
- Simple text response: 1 step. Tool calls: 1 step per LLM iteration.
- During `convertToModelMessages`, `step-start` parts split the flat `parts[]` into separate
  assistant ModelMessage blocks per step.

## Rounds (data-round markers)

- A scenario has multiple assistant rounds; they are merged into ONE assistant `UIMessage`.
- Each round is marked with a `data-round` part `{ type: "data-round", data: { hidden: bool } }`
  inserted before the round's parts (streamed as a `data-round` SSE chunk, persisted the same way).
- `RoundDefinition.hidden` (default `false`) marks intermediate rounds hidden; the final answer
  round is visible. Persisted per-round in `rounds.hidden`.
- Frontend: `getRenderableParts(message, showHidden)` (utils/ai.ts) drops hidden rounds' parts for
  non-admins (`showHidden` = `isAdmin`) and strips structural markers (`step-start`, `source-url`);
  admins see everything. Sources are rendered separately via `getMessageSources(message)`, which
  reads the raw `parts[]` directly (no hidden gating), so they stay visible to everyone.
- Ordering invariant: `data-round` is emitted after the round's first `LlmCallStart`, so the `start`
  chunk (message id) always precedes it — otherwise the SDK would push a duplicate message.

## Tools

- Frontend does NOT auto-execute tools. `onToolCall` is undefined in Chat constructor.
- Set `providerExecuted: true` on all server-side tool chunks.
- Frontend tool rendering: `MessageContent.vue`, switch by `getToolName(part)`.
- Each tool component expects a specific output shape — mismatch causes
   `TypeError` during render, potentially freezing the UI.

## Frontend flow

- Home page (`index.vue`): `createChat()` → `POST /api/chats { firstMessage: prompt, model }`
  → `router.push('/chat/{id}')`
- Chat page (`[id].vue`):
  1. `GET /api/chats/{id}` → loads chat + messages (one user `UIMessage` + one assistant `UIMessage` per scenario)
  2. `new Chat({ id, messages, transport: DefaultChatTransport({ api: '/api/chats/{id}', headers, prepareSendMessagesRequest }) })`
     — `model` is injected per-request via `prepareSendMessagesRequest` → `buildSendMessageBody`
     (`utils/chatTransport.ts`, added only for new submissions), not a static transport `body`
  3. `onMounted`: if `isOwner` and `messages.length === 1`, calls `chat.regenerate()` (triggers continuation of the pending scenario)
- `chat.sendMessage({ text })`: appends user text, POSTs `{ trigger: "submit-message" }`
- `chat.sendMessage({ text, messageId })`: edit — backend deletes the scenario + reruns
- `chat.regenerate({ messageId })`: backend deletes the target scenario (+ later ones) and reruns `stream_new` with the stored user message (model taken from `scenario.name`, not from the frontend selector)
- Voting is keyed by `message.metadata.scenarioId`, not by message id.

### Frontend data schemas & validation

Use **Zod** (`zod` v4, already a dependency) for all data schemas, API response
validation, and tool input schemas — do not hand-roll type guards.

- Define the schema next to its domain type and derive the type from it with
  `z.infer`, so the type and the validator can never drift apart
  (e.g. `ui/src/types/branding.ts` exports both `brandingSchema` and `type Branding`).
- Parse untrusted data (API responses, SSE chunks) with `schema.parse(...)` or
  `schema.safeParse(...)`. Tool inputs use `inputSchema: z.object({...})`
  (see `ui/src/tools/*.ts`).
- Backend optional fields serialize to JSON `null` — mark them `.nullish()`
  (or `.nullable()`) rather than `.optional()`.

## Language

- All documentation, code comments, commit messages, and communication must be in English.
- `TODO.md` at the project root is the single source of truth for future work items.
  If the user asks to add a task for later, add it to `TODO.md`.
  When a task is completed, check `TODO.md` and remove the corresponding entry if present.
- `BRANDING.md` documents product branding configuration. Whenever branding
  behavior, the `CHIROO_BRANDING__*` env vars, or their defaults change, update
  `BRANDING.md` (and keep the README pointer in sync).

## Logging rules (normative)

The level matrix below is MANDATORY. Any deviation from it must be listed in the
Exceptions subsection of this section — unlisted deviations are forbidden.

### Level matrix

| Outcome | Level |
|---|---|
| Success / positive outcome (`status = "success"` or a positive value) | `info!` |
| Pipeline start whose outcome is not yet known (`status = "started"`) | `info!` |
| Non-success at the service/handler/central level (`status = "failed"`, `"not_found"`, or another documented non-success value) | `warn!` |
| Server-internal failure surfacing as 5xx (central logger, fatal background failures) | `error!` |
| Infra detail (repositories, clients — the `debug` tier) and the internal LLM trace | `debug!` (exceptions 1–2) |
| `trace!` | only as a payload-detail companion to the `debug!` LLM trace in `llm_client` (the `*_json` lines) |

Rationale: errors are rare and deserve attention — a `warn`-only view
(`RUST_LOG=warn`) must show every failure; `info` shows successes only.
Background-task failures are `warn!` (the loop continues); `error!` only when the
task dies or the failure blocks a mandatory pipeline step.

### The `status` field

- ALWAYS the last field of the log macro.
- Every log line that records an operation outcome carries a `status` field; bare
  startup/shutdown announcements (`main.rs`) are exempt.
- Vocabulary: `"success"` | `"failed"` | a documented non-success value from the
  canonical list below. Any new token must be added to that list in the same change.
- Result data goes in as structured `key = value` fields, not in the message string.

Canonical non-success/positive tokens (code inventory):
`"not_found"`, `"started"`, `"completed"`, `"completed_with_errors"`,
`"index_failed"`, `"qdrant_cleanup_failed"`, `"collection_delete_failed"`,
`"invalid_token"`, `"refresh_failed"`, `"session_lookup_failed"`, `"user_not_found"`,
`"user_locked"`, `"last_login_update_failed"`,
`"openai_api_internal_error"`, `"update_scenario_failed"`, `"cleanup_failed"`,
`"prompt_rendered"`, `"round_start"`, `"llm_call_start"`, `"llm_call_start_json"`,
`"llm_call_finish"`, `"llm_call_finish_json"`, `"round_finished"`, `"round_finished_json"`,
`"usage_grace_timeout"`, `"usage_drain_failed"`, `"collection_created"`, `"collection_deleted"`,
`"oidc_client_created"`, `"jwks_fetch_started"`, `"jwks_fetched"`,
`"cache_miss"`.

### Spans

- All public methods in `server/src/services/*.rs`: `#[instrument(skip(self))]`
  (skip large/non-Debug/secret args); wraps execution in a span with method name and
  parameter values. Private helpers and constructors are NOT instrumented; do not
  manually log entry params — the span covers that.
- **Span propagation across `tokio::spawn` is MANDATORY** — a spawned task that calls
  instrumented services must inherit the caller's span, otherwise the whole pipeline
  loses its `chat_id`/`scenario_id` context:
  ```rust
  let span = Span::current();
  tokio::spawn(async move { /* ... */ }.instrument(span));
  ```
  (take `Span::current()` in the caller's context, before the spawn).
  Known sites: `AiService::spawn_scenario`, `LlmClient::execute_round`,
  `AuthService::start_background_jobs`. Startup spawns with an empty caller span
  capture an empty span — allowed, nothing is lost.
- `SecretBox` is safe to log — its `Debug` impl redacts the value.
  Skip plain-string secrets explicitly: `#[instrument(skip(self, code, state))]`.

### Error detail

- Error detail must never be dropped: where the source error is `InfraError`, use
  `map_err(AppError::from)` (or an equivalent that carries the error through) instead of
  `map_err(|_| AppError::InternalServerError)`.
- `InfraError` variants carry the source message as a payload (`NotFound(String)`,
  `Conflict(String)`, `InternalServerError(String)`); `map_infra_error` and the `From`
  impls must capture it, not discard it.
- `AppError::Infra` carries the full detail; `AppError::into_response` is the central
  error log — 5xx → `error!`, 4xx → `warn!` — so even errors propagated with a plain
  `?` reach the log with full detail. Client responses stay generic; only the log gets
  the detail.
- Any surface that builds its own error response instead of `AppError::into_response`
  (the OpenAI-compatible API via `OpenAiApiError::from`) MUST log the error itself at
  the same levels (5xx → `error!`, 4xx → `warn!`) at the conversion point, where the
  detail still exists.

### Exit logging

- Success: `info!(key = value, status = result.status())`.
- Failure: `warn!(error = e.to_string(), status = result.status())`.
- Async pipelines: the method that spawns the work logs `status = "started"` (NOT
  `"success"` — success is only known when the pipeline finishes); the pipeline logs
  its own terminal outcome (e.g. `completed` / `completed_with_errors` / `failed`).

Example (service exit):
```rust
use tracing::{info, instrument, warn};

#[instrument(skip(self))]
pub async fn delete_chat(&self, chat_id: &ChatId, user_id: &UserId) -> Result<(), AppError> {
    let result = /* ... */;
    match &result {
        Ok(()) => info!(status = result.status()),
        Err(e) => warn!(error = e.to_string(), status = result.status()),
    }
    result
}
```

### Exceptions (the only permitted deviations — a new one must be added here)

1. `debug` tier in infra: repositories (`map_infra_error`, `map_json_error`) and clients
   (qdrant, embedding, rerank, oidc, llm) log error detail at `debug` — the detail is also
   carried upward via `InfraError`/`AppError` and re-logged at `warn` by the service or
   the central logger. Enable with `RUST_LOG=debug` to see the call tree nested under
   the service spans.
2. Internal LLM trace in `llm_client` and the `run_scenario` round loop in
   `ai_service` (`round_start`, `prompt_rendered`, `llm_call_start/finish`,
   `round_finished`, `usage_grace_timeout`, usage drain, the `*_json` `trace!` lines,
   and the round-complete `debug!(reason = …, status = "success")` lines) — `debug`.
3. Routine auth success: `verify_or_refresh` logs valid/refreshed at `debug`
   (per-request noise); auth failures stay at `warn`.
4. `cleanup_expired` with `deleted = 0` — `debug` (nothing to report).
5. Admin-middleware rejections (403) — `debug`.
6. `BannerService::list_all` success — `debug` (the public list is polled by the frontend
    every 30 s; the failure path stays `warn`).
7. `SuggestionService::list_all` success — `debug` (the public list is loaded on home page
    mount; the failure path stays `warn`).
8. OIDC client lifecycle in `oidc_client`: `OidcClient::new` logs
    `status = "oidc_client_created"`, and the cached `fetch_jwk_set` method logs
    `jwks_fetch_started` / `jwks_fetched` — `info`: rare, important events (the
    client is created once per process, lazily on the first request via
    `Arc<OnceCell>`; JWKS is refetched at most once per cache TTL), meant to be
    visible at the default log level. This departs from the client "no entry/exit
    logging" convention; client error detail stays at `debug` (exception 1).
9. Auth lookup cache misses in `auth_service`: the `#[cached]` bodies of
    `lookup_session` / `lookup_user_by_sso_id` log `status = "cache_miss"` at
    `debug` — a `#[cached]` body runs only on a cache miss, so this is the only
    visibility into how often the auth middleware actually hits the DB (cache
    hits are invisible by design; at most one line per session/user per TTL).
    This departs from "private helpers are NOT instrumented / no manual entry
    logging"; no secret material is logged (the cookie token, not even its
    hash, is never logged).

### Repository & client conventions (the `debug` tier)

All public functions in `server/src/infra/repositories/*.rs` and public methods in
`server/src/infra/clients/*.rs` get `#[instrument(level = "debug", skip(...))]`:

- Log errors at the point they are caught — no entry logging, no exit `status`
  logging (that rule is for services only). Use `debug!(error = ..., status = "failed")`.
- Clients: inline `debug!` inside the `map_err` closure of each network call.
- Repositories: route DB errors through `map_infra_error` (`infra/errors.rs`),
  which logs at `debug` and converts to `InfraError` with the message payload.
- Skip `self` and `pool` always, plus any argument that is large, not `Debug`, or
  secret: byte blobs (`&[u8]`, `Vec<f32>`), content payloads (`NewMessageDb`,
  `DocumentChunk`, `CreateDocument`), `SecretBox`, tokens/codes, `metadata: &Value`.
- Do NOT instrument constructors (`new`) or private/helper methods.

Examples:
```rust
// client — network call error
.map_err(|e| {
    let msg = e.to_string();
    debug!(error = msg, status = "failed");
    AppError::QdrantError(msg)
})?;

// repository — DB error via shared helper
pub(crate) fn map_infra_error<E>(e: E) -> InfraError
where
    E: fmt::Display,
    InfraError: From<E>,
{
    debug!(error = e.to_string(), status = "failed");
    InfraError::from(e)
}
```

## Formatting

- After making changes to Rust code under `server/` and verifying it compiles (`cargo check`), always run `cargo fmt` in the `server/` directory.

## Testing & coverage (server)

All backend tests live in-module (`#[cfg(test)] mod tests` inside `server/src/**`); there is no
`server/tests/` directory. Run them from `server/`:

- `cargo test` — unit tests only. Tests that need external services are marked
  `#[ignore = "..."]` and are skipped.
- `cargo test -- --ignored` — integration tests only (the ignored ones).
- `cargo test -- --include-ignored` — everything in one run.

Integration tests require two external services:

- **PostgreSQL** for the DB-backed tests (services/repositories). Connection comes from
  `TEST_DATABASE_URL`; default `postgres://chiroo:1234@127.0.0.1/chiroo_tests`. Migrations are
  applied automatically on first use.
- **A local LLM server** (OpenAI-compatible, e.g. llama.cpp) for the `llm_client` round tests
  (tool-call loop, reasoning). Base URL and model come from `TEST_LLM_BASE_URL` (default
  `http://127.0.0.1:8888/v1`) and `TEST_LLM_MODEL` (default `Qwen3.8-27B`). The model must support
  tool calls and emit `reasoning_content`.

### Coverage

Coverage is measured with `cargo-llvm-cov`; an alias is configured in `server/.cargo/config.toml`
that already forwards `-- --include-ignored`, so one command runs unit + integration tests and
prints the combined report:

```bash
cargo cov            # run ALL tests (unit + integration) + combined report
cargo cov --html     # same, plus an HTML report at target/llvm-cov/html/index.html
cargo cov -- --test-threads=4
                     # extra flags after -- are forwarded to the test runner
```

One-time setup on a new machine:

```bash
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov
```

Reports are written to `server/target/llvm-cov/` (gitignored).

## Code rules

- Before writing a manual implementation of anything — parsing, conversion, verification,
  algorithm selection, key extraction — search the API surface of crates you already
  depend on FIRST. Use docs.rs for the EXACT version in `Cargo.lock`, not latest.
- Prefer: a method that already does what you need over manual code; a `From`/`TryFrom`
  impl over manual field mapping; a dedicated module like `jwk` or `crypto` over ad-hoc
  structs and functions.
- The same "search what already exists" rule applies inside the repo: before writing a
  private helper in a handler/service/repository (date parsing/formatting, text handling,
  crypto, request-parts extraction), check `server/src/utils` first — its `mod.rs`
  re-exports the shared helpers (`parse_rfc3339`, `parse_optional_rfc3339`, `rfc3339`,
  `JsonExtractor`, `PathExtractor`, `LogView`, `with_document_title`, plus the `crypto`
  module: `random_token`, `sha256_hex`, `encrypt`, `decrypt`). Never duplicate them
  privately. A genuinely new reusable helper goes into the matching `utils` module
  (re-exported from `utils/mod.rs`), not inline at the call site.
- If you find yourself writing string splitting, base64, manual JSON digging, or
  match-on-algorithm-enum — stop. Ask: "Does the library already do this?"
- If you've searched and genuinely found nothing suitable in any existing dependency,
  **do not implement from scratch**. Tell the user what you need and ask how to proceed.
- Applies universally across all crates and domains — JSON, JWT, SQL, HTTP, crypto, etc.

## Auth architecture

- OIDC provider: Keycloak (configurable). Backend is a confidential client, auth code flow.
- Stateless state token: `{redirect, nonce, exp}` signed with HS256 via `jsonwebtoken`.
  No server-side in-memory or DB storage for pending auth states.
- Sessions stored in `sessions` table: `provider_sid`, `access_token`, `refresh_token`,
  `cookie_token_hash`, `expires_at`. Cleanup via periodic task (interval configurable,
  default 10 min).
- `AuthUser` domain type in `domain/models/auth_user.rs`: `{ user: User, session_id: Option<String> }`
  — it carries the full user, resolved once at the auth layer; the user id is
  read from the field `auth_user.user.id`. `session_id` is the DB session
  UUID for requests attached to a server session (the cookie path) and `None` for
  stateless requests (Bearer).
  Used as an Axum extractor (impl `FromRequestParts` in `middleware/auth.rs`).
  Injected into request extensions by `auth_middleware`.
  Because the full `User` row is available, `admin_middleware` reads
  `auth_user.user.admin` with no extra DB lookup, and handlers (e.g. `get_session`,
  KB search) use `auth_user.user` instead of per-request `user_service.get_user` calls.
- `AuthService` holds `OidcClient` in a `tokio::sync::OnceCell` — lazy init, OIDC server
  may be unreachable at startup.
- `verify_token(token, jwks, issuer)` is a pure function — testable without async/HTTP.
  Uses `jsonwebtoken::jwk::JwkSet::find(kid)` + `DecodingKey::try_from(jwk)`.
  Algorithm taken from token header (`header.alg`), not JWK.
- `AuthResult` enum: `Valid(AuthUser)`, `Refreshed(AuthUser, cookie_token)`, `Expired`, `Invalid`,
  `Locked`. `AuthService::verify_or_refresh(cookie_token)` does a single session lookup by the
  cookie token's SHA-256 (`sessions.cookie_token_hash`), joining `users` so the full user row
  (locked flag, admin flag, profile) comes back in the same query (no second round-trip per
  request) — the user is embedded directly in the `AuthUser`. A cookie token that matches no
  session row is `Invalid` (`status = "not_found"`).
  Staleness: on the cookie path the user row is cached by `lookup_session` (TTL 10 s), so
  profile/admin/locked flags are at most ~10 s stale — the same behavior `locked` already had.
- User locking (`users.locked`): a locked user is rejected with 401 at the authentication layer
  on all three paths — cookie (`verify_or_refresh` → `AuthResult::Locked`, before token
  verification/refresh, so locked sessions are never refreshed), Bearer (`verify_api_token`
  checks the already-loaded user, free) and the OIDC callback (`handle_callback` refuses to
  create a session for a locked user; the callback redirects to `/auth/error`, breaking the
  401 → login-redirect → 401 loop). Sessions are NOT deleted on lock — they are blocked
  per-request and expire on their own, so unlocking restores access. All three paths log
  `status = "user_locked"`. Locking is set through the admin API
  (`PATCH /api/admin/users/{id}/locked`) or the internal API / CLI
  (`PATCH /internal/api/users/{id}/locked`, `chiroo-cli user change
  --lock/--unlock`) — both delegate to the same `UserService::set_locked`.
  Admin users cannot be edited, locked or
  deleted through any API — the admin API (`PUT/PATCH/DELETE
  /api/admin/users/...`) and the internal API (`DELETE
  /internal/api/users/{id}`) both reject an admin target with 400; demote
  them first via the internal API / CLI (`chiroo-cli user change --admin
  no`), then the user becomes mutable.
- Refresh flow: when the stored access token is expired, `verify_or_refresh` calls
  `refresh_session` — which refreshes via OIDC, generates a fresh cookie token, upserts the
  new tokens, and returns new `AuthUser` + the new `cookie_token` (`Refreshed`). The cookie
  token is rotated on every session upsert (login and refresh); middleware sets `Set-Cookie`
  with `path=/api` on the response. A *failed* refresh surfaces as `Expired` → middleware
  returns 401.
- Public `auth_middleware` (`middleware/auth.rs`) accepts two credential forms, Bearer
   first: a valid `Authorization: Bearer <OIDC access token>` authenticates statelessly via
   `AuthService::verify_api_token` (no session lookup, no refresh, `session_id: None`).
   An `Authorization` header that is present but not a valid Bearer token (foreign
   scheme, malformed, empty token, or a token that fails verification) is a 401 —
   there is no fallback to cookies; the cookie flow is used only when no
   `Authorization` header is sent at all. The OpenAI-compatible API
   keeps its own middleware (`openai_auth_middleware`, also in `middleware/auth.rs`):
   same Bearer mechanism, but with the OpenAI 401 envelope and no cookie path.
- CSRF middleware (`middleware/csrf.rs`): applied after auth, enforced only for
  session-bound requests (`AuthUser.session_id.is_some()`); stateless Bearer requests
  skip it (a cross-site origin cannot forge the `Authorization` header). On
  POST/PUT/PATCH/DELETE it validates the `x-csrf-token` header matches the `csrf-token`
  cookie (JWT HS256 with `{jti, sid}`), verifies the JWT signature, and checks `sid` in
  the JWT matches `AuthUser.session_id`; 401 on any failure. Cookie set in OIDC callback
  (non-HttpOnly, path=/).
- `access_token` cookie: carries an opaque 128-bit session token (CSPRNG, base64) — NOT the
  OIDC access token, so the cookie stays well under the 4 KB cookie size limit. `HttpOnly`,
  `path=/api`, `SameSite=Lax`, `Secure` if HTTPS. Only its SHA-256 hex is stored
  (`sessions.cookie_token_hash`), so a DB dump cannot be used to replay a session; the
  Bearer path (`verify_api_token`) still takes the raw OIDC access token.
- `csrf-token` cookie: non-HttpOnly (JS reads it for header), `path=/`, `SameSite=Lax`.
- Cookies are read via `axum_extra::extract::cookie::CookieJar` and Bearer tokens via
  `axum_extra::TypedHeader<Authorization<Bearer>>` (both used as extractor parameters in
  `auth_middleware` / `csrf_middleware` / `openai_auth_middleware`). `Authorization<Bearer>`
  decoding is syntax-only (scheme + non-empty token); all token validation is
  `AuthService::verify_api_token`.
- Frontend: `apiFetch` with 401 interceptor → `POST /api/auth/login` → `{loginUrl}` →
  redirect to Keycloak. Dedup via `loginPromise`.
- Session TTL: session expiry comes from the refresh token's own `exp` claim when present;
  otherwise it falls back to `now + access_token_expires_in × session_ttl_multiplier`
  (multiplier configurable, default 10).
- Ownership checks: `chat_service::check_ownership(chat_id, user_id)` → lightweight
  `SELECT EXISTS(...)` via `chat_repository::is_owner`. Used in `send_message`, `get_votes`,
  `vote` handlers. One exception: `GET /api/chats/{id}` bypasses ownership for admins —
  `chat_repository::get_by_id` takes the viewer's `User` and skips the owner/public
  filter when `user.admin` is set (view-only; all mutating endpoints keep
  `check_ownership`).

## AI service (`services/ai_service.rs`)

### Dependencies

`async-openai = { version = "0.40", features = ["chat-completion", "byot", "embedding"] }`

`AiService` owns `Client<OpenAIConfig>` and a model name. It orchestrates a whole `Scenario` (multiple rounds) per request; `LlmClient` (`infra/clients/llm_client.rs`) executes a single round. Each request spawns a tokio task that runs the round loop, accumulates events, persists rounds incrementally, and forwards SSE events. Handler only maps `StreamEvent → SseChunk → SSE`.

### `byot` (Bring Your Own Types)

async-openai's standard `ChatCompletionStreamResponseDelta` does **not** include vendor-specific fields like `reasoning_content` (Qwen, DeepSeek). `byot` feature generates `create_stream_byot<T, R>` — you provide your **own** response type `R: DeserializeOwned + MaybeSend + 'static`:

```rust
#[derive(Deserialize)]
struct CustomDelta {
    content: Option<String>,
    #[serde(rename = "reasoning_content", default)]
    reasoning_content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<ChatCompletionMessageToolCallChunk>>,
}

#[derive(Deserialize)]
struct CustomChoice {
    delta: CustomDelta,
    finish_reason: Option<FinishReason>,
}

#[derive(Deserialize)]
struct CustomChunk {
    choices: Vec<CustomChoice>,
}

type CustomStream = Pin<Box<dyn Stream<Item = Result<CustomChunk, OpenAIError>> + Send>>;

let mut stream: CustomStream = client.chat().create_stream_byot(request).await?;
```

**Critical**: `create_stream` (non-byot) forces `stream: Some(true)` on the request before sending. `create_stream_byot` does NOT — the request param is generic `T0: Serialize`. You MUST call `.stream(true)` on the request builder explicitly.

### Tool-call loop

`run_round` uses a plain (unlabeled) `for step in 0..params.max_llm_calls` loop. Each iteration
calls `run_one_llm_call`, which streams one LLM call and returns a `StepResult`:

- `Stop { message, usage }` — final answer: append the message to the round, send
  `LlmCallFinish` and `return Ok(())` (the round is complete).
- `ToolCalls { message, completed_tools, usage }` — tools are executed at the end of the loop
  body, their results pushed to `messages`, and the loop naturally proceeds to the next step.
- `Err` — send an `Error` event and bail.

Loop exhaustion (call limit reached): if the round produced any output it is closed cleanly with
`LlmCallFinish(Stop)`; if it produced nothing, an `Error` event is sent.

### Scenario orchestration

Two public entry points (both return `(ScenarioId, MessageId, scenario_name, Stream<MessageStreamEvent>)`, where `scenario_name` is the resolved scenario/model id used for the `start` message metadata):

- `stream_new(chat_id, model, user_message, user_name)` — new turn: build a `Scenario` (status `Running`, `rounds=[user]`), persist, run all assistant rounds.
- `stream_continue(chat_id, scenario, user_name)` — resume an incomplete scenario from `next_round = scenario.rounds.len() - 1`.

`run_scenario` (private):
1. Resolves `ScenarioDefinition` by model name (`scenario_by_name`).
2. Loads all scenarios via `scenario_service.get_scenarios_for_chat(chat_id)` and builds
   the LLM history with the private pure function `build_history(scenarios, current_scenario_id)`:
   - the current scenario (continue only, passed as `Some(id)`) is included **in full** —
     its hidden rounds carry the tool outputs that later rounds of the same scenario depend on;
   - past scenarios contribute only their **visible** rounds (`hidden == false`), trimmed to
     text parts (reasoning / sources / tool calls dropped), capped to the most recent
     `PAST_HISTORY_LIMIT` (= 5, constant in `ai_service.rs`).
   For a new turn the scenarios are loaded **before** `insert_scenario` (the current
   question lives in the round prompt templates, not in history); for continuation
   they are loaded **after** `update_scenario` (already-run rounds must be visible).
3. Runs each round via `llm_client.execute_round`, collects the completed `Round { message, sources, hidden, usage }`, saves it incrementally with `insert_round`.
4. Sets `Completed` (or `Failed`) and does a final full `update_scenario`.

The `start` chunk's `messageId` is the **first assistant round's** `message.id` (pre-generated, forced onto round 0 via `message_id_override`).

Regeneration: `send_message` with `trigger: "regenerate-message"` + `messageId` → `find_scenario_by_message` (matches any round's message id) → delete that scenario + later ones → `stream_new` with the stored user message (`scenario.rounds[0]`) and model `scenario.name`.

### Control flow

```
AiService.stream_new / stream_continue → mpsc channel → tokio::spawn run_scenario:
  └─ per round: build OpenAI request with tools
  └─ llm_client.execute_round → run_round: for step in 0..max_llm_calls
        └─ send LlmCallStart (RoundMarker on step 0)
        └─ run_one_llm_call → create_stream_byot → iterate chunks
             ├─ reasoning_content → ReasoningDelta
             ├─ content → TextDelta
             ├─ tool_calls → ToolCallStart/Delta
             └─ StepResult:
                  ├─ ToolCalls → execute tools → next iteration
                  ├─ Stop → send LlmCallFinish → return
                  └─ Err → send Error → return
   └─ append Round { message, sources, hidden, usage } → insert_round (incremental)
```

The spawned task runs under the caller's span (propagated via `Span::current()` +
`.instrument`), so every service call inside the pipeline keeps its `chat_id`/`scenario_id`
context. Failures inside the spawned task are logged at `warn` (the `spawn_scenario` closure
logs a `run_scenario` error with full detail; a round that produced no final message logs
`status = "failed"` before the scenario is marked `Failed`). A finished run logs a summary
with `rounds`, `tool_errors` and `duration`: `status = "completed"` (info) or
`"completed_with_errors"` (warn — the LLM answered with a failed tool, a degraded run).
The `stream` method logs `status = "started"` at spawn time, never `"success"`.

## KB indexes & search filters

Knowledge bases have a nullable `indexes` JSON attribute declaring which top-level
document-metadata fields are indexable/filterable. Admin-set via the internal API or
`chiroo-cli kb create/update --indexes`. Shape: `{"<field>": {"type": "<type>", "description": "<text>"}}`;
allowed types: `keyword, integer, float, bool, datetime, uuid`. Only top-level
document-metadata keys are indexable (field names may not contain `.`). Validated at
write time — 400 on bad input.

Domain types:
- `domain/models/kb_index.rs` — `IndexType`, `KbIndex`, `KbIndexes::parse`.
- `domain/models/search_filter.rs` — `SearchFilter`, `from_json_value` (parses the
  `filters` argument of the LLM tools and the public KB search API),
  `validate` (against a `KbIndexes`), `scope`.

Qdrant: the chunk payload stores the document `metadata` as a structured object under
the payload key `metadata` (NOT a JSON string); the indexable path is always
`metadata.<field>`. Field indexes are created/removed/retyped by
`QdrantClient::sync_field_indexes` on KB create/update — Qdrant backfills new indexes
over existing points, so changing `indexes` needs no document reindex. NOTE: after the
string→object payload format change, existing collections need a one-time
`chiroo-cli kb reindex --mode full` for filters to work on old chunks.

The internal update endpoint (`PUT /internal/api/knowledge-bases/{id}`) is a full
replace: omitting `indexes` in the request resets it to null, which also removes the
KB's Qdrant `metadata.*` field indexes on the following sync. `chiroo-cli kb update`
pre-loads the current KB to preserve omitted values; to clear indexes via the CLI pass
`--indexes '{}'` (an explicit `null` to the API clears them directly).

Search: two tools — `search_in_all_kbs` (broad search across all KBs, or a subset via
`kb_ids`; no filters) and `search_in_kb` (single KB by id; `filters` validated strictly
against that KB's indexes). Filter format ("form A"):
object, conditions combined with AND, no nesting; a bare scalar value = equality; a range
= object with any of `eq/gt/gte/lt/lte`; ranges only for `integer`/`float`/`datetime`;
datetime values are RFC 3339 strings. Datetimes have second granularity (Qdrant datetime
indexes truncate sub-seconds). Filters are applied to both hybrid-search prefetches
(dense + BM25) via `search_hybrid(..., filter)`.

The system prompt (`prompts/global_system.md`) lists each KB's "Filterable metadata
fields".

## Public KB API (`/api/kb`)

Authenticated public surface for KB browsing and search (the internal API remains the
management surface). Same public auth as `/api/chats` (cookie session or Bearer); nested
inside the `protected` router in `routes.rs` (shared `csrf_middleware` + `auth_middleware`
layers, no separate router).

- `GET /api/kb/list` → `{ kbs: [{ id, name }] }`.
- `GET /api/kb/{id}` → full KB: `id, name, description` (raw Tera), `renderedDescription`,
  `public, metadata, language, indexes, createdAt, updatedAt`. 404 if absent; a
  description render error is 500.
- `POST /api/kb/search` — `{ queries, kbIds?, limit?, candidateLimit?, rerankerLimit?,
  rerankerThreshold?, rerank? }` → search all KBs (or the `kbIds` subset; unknown id → 400).
- `POST /api/kb/search/{kbId}` — `{ queries, filters?, + the same limits }`; `filters`
  are validated against the KB's indexes (400 with field-specific messages). 404 if
  absent.
- `rerank` (default `true`) skips the reranker when `false` (it takes ~95% of search
  time): chunks keep their hybrid (RRF) score, `rerankerThreshold` is ignored, and the
  cross-query merge degrades to dedup — the per-KB `limit` cap still applies, but the
  result order (by hybrid score) is only deterministic, not a quality ranking. LLM
  tools never use this mode (`SearchParams` built with `rerank: true` in `main.rs`).
- Search responses: flat `chunks[]` globally sorted by score desc, per-KB `limit` cap
  (response size up to `limit × N_KB`); chunk fields: `id, kbId, kbName, documentId,
  title, url, content, score, metadata, chunkIndex, chunkTotal, query` (`query` = the
  query that yielded the chunk's max rerank score; with `rerank: false`, the query that
  kept the chunk through dedup). Optional params fall back to the
  `search.*` config defaults via `SearchParams::try_new`.
- Handlers in `handlers/kb/` (`kb.rs` — list/get, `search.rs` — search) with their own
  DTOs, not shared with the internal API.

## OpenAI-compatible API (`/api/openai/v1`)

A stateless, OpenAI-client-compatible surface for scripts and integrations.
Enabled by default; mounted only when `openai_api.enabled` is true
(`CHIROO_OPENAI_API__ENABLED`), otherwise the routes 404.

- Auth: OIDC access token via `Authorization: Bearer` (dedicated middleware
  `openai_auth_middleware` in `middleware/auth.rs`, NOT the cookie/CSRF
  middleware). No `sk-`/static
  keys. The token is verified against the JWKS (signature, issuer, `exp`) via
  `OidcClient`, and the user is resolved strictly by `users.sso_id = sub`
  (`AuthService::verify_api_token` → `AuthUser (session_id: None)` in request
  extensions).
  No session lookup, no refresh, no cookies. Unknown `sub` → 401.
- Wire format: OpenAI shapes, snake_case (no camelCase renames). Errors use the
  OpenAI envelope `{"error": {message, type, param, code}}`; 401s carry
  `WWW-Authenticate: Bearer`.
- `POST /chat/completions` is stateless: the caller sends the full
  `messages[]`; Chiroo creates a normal chat (`ChatService::create_chat_shell`,
  no auto scenario) and runs one scenario via `AiService::complete` (synchronous
  drain of the normal scenario pipeline; `system`/`developer` messages are
  appended to the global prompt via `TemplateContext.client_system`, never
  replacing it). The provided history is used for the LLM but not re-persisted.
- Rejected explicitly: `stream: true`, client tools, `response_format`,
  `n != 1`, `logprobs`; sampling fields are ignored. Model ids are native
  (`simple`, `deep_research`) — no aliases.
- Response extensions: `sources` (deduped across all rounds, incl. hidden) and
  `chiroo` (`chat_id`, `scenario_id`).
- Service users are created/deleted explicitly (internal API `POST/DELETE
  /internal/api/users`, CLI `chiroo-cli user create/delete`); deletion keeps
  chats by default, `?purgeChats=true` / `--purge-chats` deletes them in one
  transaction.
