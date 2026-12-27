# Architecture

ATLAS is a desktop application with a React webview and a Rust backend. Ollama runs as a separate local service.

```mermaid
flowchart LR
    UI["React webview"] -->|"Typed Tauri commands"| Native["Rust backend"]
    Native -->|"Streaming replies"| UI
    Native -->|"Loopback HTTP"| Ollama["Local Ollama service"]
    Native --> DB["Local SQLite database"]
    Native --> Files["User-authorized project files"]
```

Start with [the UI service](../src/services/studio.ts) and [the Tauri command registration](../src-tauri/src/lib.rs) when tracing a feature across the desktop boundary. The [application service](../src-tauri/src/studio.rs) handles inference and cancellation. The [workspace module](../src-tauri/src/workspace/) handles project files, indexing, retrieval, and editor operations.

## Desktop foundation

One Tauri 2 process hosts a React and TypeScript webview. Vite bundles local fonts and styles. The UI owns ephemeral drafts, navigation and stream presentation. A typed service translates user actions into narrowly scoped Tauri commands and receives incremental updates via a per-request channel.

Rust owns the following boundaries.

- The application service reserves one generation slot and coordinates cancellation, conversation storage and model requests. No lock is held across network awaits.
- The context module builds the system message and selects complete recent turns, preserving the new request and reserving output. Its token estimate is deliberately separate from provider statistics.
- The Ollama adapter owns loopback HTTP, metadata checks, error translation and byte-oriented NDJSON decoding. Refer to the official [chat](https://docs.ollama.com/api/chat), [streaming](https://docs.ollama.com/api/streaming), [catalog](https://docs.ollama.com/api/tags) and [running models](https://docs.ollama.com/api/ps) contracts.
- SQLite in the local app data directory stores conversations, individual messages, their completion status and model metadata, and preferences. The storage boundary owns transactions and schema versioning.

## Request lifecycle

1. The webview asks for preferences, the first history page and the Ollama catalog. Rust calls `/api/version`, `/api/tags` and, where available, `/api/ps`. No model is loaded at startup.
2. A user action creates a request ID and conversation ID. The Rust service validates input, checks for credential-like text and claims a single generation slot. A second request is rejected while the first is active.
3. The adapter verifies current tags and [model details](https://docs.ollama.com/api-reference/show-model-details) before sending user text. It checks local weight metadata and refuses remote entries and known non-chat models. Metadata is refreshed because an alias can change after the picker opens.
4. After validating conversation membership, Rust selects the system instructions by Chat or Project scope. Chat uses model knowledge and ordinary history. Only Project retrieves indexed text, applies design constraints, cites supplied labels and asks for missing project evidence. Empty projects still get project instructions. Previous answers stay in the assistant role. Both retrieval and final prompt assembly budget for the relevant system message. Context is capped by reported model capacity. At most 32 recent completed turns are considered, newest first. Whole pairs fit around the system prompt and current request. One third of the window, capped at 4,096 tokens, is reserved for output. Input costing uses text bytes and a margin, not a model-specific tokenizer. Earlier omissions are counted. Oversized requests fail before submission.
5. SQLite creates or updates the conversation and inserts the prompt in one transaction. A turn combines the user message, assistant reply, timestamp, status, model, optional error and measurements. Its initial interrupted status is recoverable on restart. The first visible token is forwarded immediately. Later updates are batched at roughly 32 ms when data arrives. The parser accepts split UTF-8 and a final frame with or without a newline. Only visible message content is displayed.
6. Stop matches the request ID and drops the HTTP future. Success, cancellation and failure write the final text and status. An abrupt process exit may retain the prompt without partial assistant output. Partial and failed turns are excluded from future context. Closing and reopening the app starts a fresh composer with previous chats in the sidebar.

## Limits and storage

The command layer exposes catalog, inspect, generate, cancel, preferences, save_preferences, conversations, turns, rename, remove and workspace. No unrestricted HTTP, file or execution interface is registered. The fixed server has a three-second connect timeout. Inference has a 120-second read timeout and a 15-minute overall deadline. A stream frame is limited to 1 MiB, visible output to 512 KiB, and metadata to 8 MiB.

The local SQLite schema uses foreign-key cascades, a single settings record, indexed conversation timestamps, per-conversation turn order and WAL journaling. History pages contain 50 chats or 30 turns. Search uses bound SQLite substring queries. Project excerpts use a separate FTS5 index. Ollama supplies token counts and nanosecond durations when available. First visible token latency is measured in the adapter. An absent value is never treated as a measured zero.

## Phase 2 · Project workspace

React renders a shared composer for two independent in-memory conversations. The left ChatHistory always requests global conversations. The right Chats tab mounts a second history keyed by project ID with independent search and paging. Selecting a left-side conversation, pressing Chat or closing the project clears the active project and one-turn selections. Collapsing the right panel only changes visibility. A separate project thread, draft and selected model survive a round trip through Chat until another project is selected. An unselected project library has no composer. The Rust conversation membership check remains authoritative. The service in `src/services/studio.ts` translates project actions to one tagged Rust command. The native command runs blocking file or SQLite work off the UI thread, uses its own connection and claims the inference slot to serialize index mutations with local generation in the same app instance.

- **Schema 2** adds projects, authorized roots, sources, FTS5 chunks, editor checkpoints, project membership and per-turn citations. A transaction upgrades schema 1 after a SQLite snapshot. Existing conversations remain global. Deleting a project explicitly deletes its conversations and cascades through its local index and memory. The disk originals remain untouched.
- **Imports** use a native picker, then a stored root identity and a relative path or a single allowed leaf. Refresh walks eligible files, compares SHA-256 content digests and replaces changed chunks in a transaction. Folder refresh also removes stale entries. The last successful snapshot remains available offline. Text is chunked around 1,000 bytes or 48 lines. PDF locations use page numbers. DOCX locations refer to extracted text. Git hints compare raw bytes against a readable v2/v3 SHA-1 index. Filters and line ending normalization can cause differences. No Git executable runs.
- **Retrieval** uses parameterized FTS5 prefix queries and BM25 ranking, with a first pass across distinct sources. Overview questions and queries without matches can include opening passages. Exact search uses ripgrep's Rust matcher and searcher on indexed text. Matches spanning chunk boundaries may be missed. The requirements, up to eight one-turn selections and excerpts from pinned sources take priority. Excess mandatory context fails before inference. Optional excerpts use remaining budget, leaving room for recent turns. Archived material requires explicit selection and is labeled in the prompt.
- **Provenance** records the supplied labels and locations with the original user question. The UI numbers these labels independently of any citations generated by the model. Studio stores no immutable historical copy of the exact prompt excerpts. A project revision counter changes on content, flag or brief updates. Only turns from the same counter are eligible as history. One-turn attachments use a negative counter to prevent a comparison from reintroducing obsolete facts later.
- **Editing** lazy-loads Monaco and its local worker. A review-only diff precedes the native confirmation. Rust reopens the target, checks its current version, persists a checkpoint, writes through the verified handle and reindexes. Review rollback uses the same path. There is no model-initiated editing or process execution.

## Extension points

Add a bounded orchestration state machine in Phase 3 with typed tool descriptors, user approvals and an append-only audit. Keep retrieval, validation and model roles independent of the rendering layer. Plan sequential inference to fit memory-constrained laptops. Prompt assembly and retrieval can improve task performance without changing model weights.
