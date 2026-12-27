# Development status

## Phase 2 fix · v0.2.2 · Independent Chat instructions

The v0.2.1 interface switched conversation scopes correctly, but the shared system message still required project citations and missing-source warnings in ordinary chats. Rust now selects Chat or Project instructions from the validated scope in `storage/mod.rs`. `context.rs` applies those instructions to the model request and input budget. `workspace/retrieval.rs` reserves space for the Project instructions. There is no new permission, database migration or change to saved answers.

- `npm.cmd run check` passed ESLint, TypeScript and 11 tests. `npm.cmd run build` passed with the existing lazy Monaco size warning.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings` and `cargo test --locked --offline` passed. All 24 deterministic tests passed. Four opt-in checks are separate. The file symlink privilege limitation below remains unchanged.
- New tests cover normal and project instructions, a project with no sources, attachment rejection outside a project and prior assistant text mentioning source warnings. The HTTP test also checks the system message serialized for Ollama.
- All three opt-in local inference tests passed. With `qwen3.5:4b` and 8,192 tokens, `live_qwen_dma` answered a DMA question directly in both a fresh Chat and a Chat with an earlier source warning. Only the project answer included the synthetic prototype codename and `[S1]`. The test used a private in-memory database. The two `live_ollama` checks streamed Llama 3.2 and Phi-3 replies and verified that Llama 3.2 retrieved a project note and Studio recorded its label.
- Built the production Windows executable, portable ZIP and MSI. Verified checksums, executable version, production app ID, matching EXE and WebView2 loader in both packages, shortcut targets and all 133 installer event references. The unsigned MSI was inspected without installation. Inference was tested at the native service and adapter layers. The production app was not opened against the user's chats.

## Phase 2 update · v0.2.1 · Chat and Project navigation

The header now has separate **Chat** and **Project** buttons. Normal chat uses a simpler home screen. Project opens the library on the right and preserves normal chat history on the left. Its **Chats** tab contains the selected project's searchable conversations. The top Chat control, × and Leave project all restore normal chat. The separate collapse icon keeps project context active.

Updated the app header, composer, sidebar, shared ChatHistory, chat and project state, ProjectPanel, styles, tests, versions and launch guide. No schema, permission or inference changes. See the [switching guide](GETTING_STARTED.md#try-a-project) for draft lifetime and shortcuts.

- `npm.cmd run check` passed lint, TypeScript and 11 tests. The new interactions cover returning to normal chat with its draft, switching between saved histories, reselecting a project, hiding the right sidebar and clearing project attachments on exit. The tests inspect the conversation, project ID and picks sent to the service.
- `npm.cmd run build` passed with the same lazy Monaco size warning. Rust formatting, locked offline Clippy with warnings denied and 22 deterministic Rust tests passed. Two opt-in tests passed against Ollama 0.40.24, including retrieval of a synthetic project codename. Llama 3.2 and Phi-3 streamed 93 and 96 frames respectively. The separate file symlink prerequisite documented below is unchanged.

- Launched the optimized Modes QA build with a separate app ID. Observed the two header controls, Chat home, normal history sidebar, project chooser and right-side library. Stopped desktop input when user activity was detected. Draft restoration and switching between populated histories were tested through React DOM.
- Rebuilt the production executable, portable ZIP and MSI. Checked the production app ID and matched the executable and loader across the release, ZIP and MSI. Verified checksums for all three releases, all ZIP license entries, both launch shortcuts and all 133 installer event references against 217 controls. The unsigned MSI was inspected without installation. The production database was not opened during this check.

## Phase 2 · v0.2.0 · Project workspace

Implemented and packaged for Windows x64. The active project supplies the main chat with the brief, selected and pinned passages, plus ranked excerpts. Older revisions can be compared explicitly. Switching or leaving scopes the chat list. Sources, labels and decisions persist in SQLite. See the [PCB walkthrough](GETTING_STARTED.md#try-a-project), [architecture](ARCHITECTURE.md) and [security boundaries](SECURITY.md).

**Gate status.** Phase 1 passed revalidation. One Phase 2 check remains blocked. Windows denied file symlink creation with error 1314. Phase 3 has not started.

### Preflight and changes

- Reviewed AGENTS.md, architecture, roadmap, security and the Phase 1 record. Verified v0.1.0 package hashes, reran the 8 frontend tests, production UI build, formatting, Clippy and 12 deterministic Rust tests. Live Ollama 0.40.22 listed nine entries and streamed 43 and 96 content frames from Llama 3.2 and Phi-3 respectively. The earlier native launch record is below.
- Added the Project panel, project service and types, editor, styles and tests. Updated the chat, prompt and storage layers, native dispatch, locked dependencies, release collection and version metadata. New native modules are in `src-tauri/src/workspace`. The database migration preserves normal conversations and takes a v1 snapshot. The test run used isolated databases.
- Fixed archived comparison labeling, fallback retrieval for broad requests, stale selections on archive and previous-scope history during switching. Large text PCB exports can be indexed read-only up to 8 MiB. Source refresh is manual. Links store a URL and pasted text only.

### Final verification

| Check | Observed result |
| --- | --- |
| `npm.cmd run check` | ESLint and strict TypeScript passed. Nine tests passed across two suites. The new DOM test opens a project, attaches an excerpt, closes the panel, sends, leaves and verifies a fresh global request. |
| `npm.cmd run build` | Passed. Vite warns about the lazy Monaco editor bundle, approximately 2.87 MB minified. It is loaded on demand. |
| Rust quality | `cargo fmt --check` and `cargo clippy --locked --offline --all-targets -- -D warnings` passed. |
| `cargo test --offline --locked` | 22 passed. Two live inference tests and one privilege-dependent test are opt-in. Coverage includes migration, cross-project isolation, context limits, PDF pages, Word XML, larger PCB files, archive comparisons, incremental indexing, ignores, exact search, conflicts and checkpoint recovery. |
| Live provider | `cargo test --offline --locked --lib live_ollama -- --ignored --nocapture --test-threads=1` passed both tests. Ollama 0.40.24 reported nine entries. Llama 3.2 and Phi-3 each streamed 96 content frames under the test cap. Llama 3.2 returned a synthetic codename present only in project memory. Studio persisted the correct source label. No model was downloaded. |
| File boundaries | Traversal, alternate streams, absolute paths, hard links, symlink attribute flags and a real NTFS junction substituted after indexing were rejected. The separate `cargo test --offline --locked --lib symlink_escape -- --ignored` failed at fixture creation with Windows error 1314, before the application could inspect the link. Rerun on a host already able to create symlinks. No security settings were changed. |
| Desktop | Opened an optimized QA build with separate identifier `com.arkabotics.studio.qa`. Verified WebView2 startup, Ollama connection, the Project button, library and creation dialog. Stopped GUI input when the window received user input. The active project panel was visible. The full import, editor and save workflow was not manually exercised in WebView2. The final release adds subsequent drive, file-size and validation changes. |
| Windows packages | The older target executable was in use. Set `CARGO_TARGET_DIR` to the absolute `src-tauri/target/phase2` path. The production Tauri build, MSI bundle and versioned collection succeeded. WiX validation required access to the Windows Installer service outside the sandbox. The production executable contains the normal app ID. No installer was run. |

### Package inspection

- Portable ZIP, MSI and checksums coexist with the original v0.1.0 packages. Both versions passed checksum checks. The v0.2.0 executable and WebView2 loader in both packages matched the release build by SHA-256. All six ZIP license files matched the portable directory.
- WiX Dark reported omitted dialog references in its decompiled view. Reading the original Windows Installer tables confirmed 133 events, 217 controls and zero unmatched references. Desktop and Start menu shortcuts target the application. The unsigned packages have not been installed or tested on a clean machine.
- The production build has not been opened against the user's database. Close earlier versions before upgrading. Test data in the QA profile is independent of production. Use the [launch instructions](../README.md#quick-start).

## Historical record · Phase 1 · v0.1.0 · 14 December 2026

Implemented and built for Windows x64. The release executable was launched on this Windows 11 machine. Desktop startup, model selection, live local inference, frontend interactions and persistence were checked through complementary tests. There was no uninterrupted manual walkthrough of a full conversation and restart in the active user window. The package was inspected without installing it. This record predates Phase 2.

## Acceptance evidence

| Requirement | Observed result |
| --- | --- |
| Native desktop launch | The optimized executable opened in WebView2 without Vite. The branded dark workspace, model picker, composer and connected indicator were visible. |
| Connection and discovery | Ollama 0.40.22 returned nine entries. Eight were local, one was a remote alias. Model details were checked on the live server. A mock HTTP test verifies remote rejection even if the alias looks local. |
| Selection and switching | The desktop showed different selected models. DOM tests switched between local entries while preserving the prior turn's model. The live adapter test used two different installed models sequentially. |
| Send and receive | Live HTTP streaming produced 44 visible content frames from Llama 3.2 and 96 from Phi-3. The second test reached the deliberately small 96-token test cap. The tests check transport and metrics, not answer correctness. |
| Stop | Rust tests closed a stalled stream and persisted a partial reply as cancelled. A DOM test checked the Stop button, its request ID and return to an enabled composer. |
| Markdown and code | Tests rendered headings, emphasis, tables and syntax-highlighted Python. They also checked that image requests, active links and raw scripts were absent. |
| Restart | A test ran the application service in three consecutive processes against an isolated SQLite file. It reloaded the completed reply, cancelled a second request, reopened both and excluded the partial turn from the next prompt. Another test checked preferences, rename, search and cascading deletion. |
| Offline handling | A closed loopback listener produced an actionable offline error. The UI test preserved a draft and re-enabled sending after refresh. The user's daemon was never stopped. |
| Build quality | ESLint, strict TypeScript, Vite production build, Rust formatting, Clippy with warnings denied, native debug compilation and the optimized Tauri build succeeded. |
| Local operation | Runtime assets are bundled. The adapter is pinned to loopback, ignores proxies, denies redirects and requires local model metadata. There are no cloud keys, mandatory subscriptions or telemetry. |

## Executed checks

- `npm.cmd run check` passed lint, type checking and 8 tests across 2 suites. React DOM tests mock the service boundary only inside the test suite.
- `npm.cmd run build` passed. The transcript and syntax highlighter load on demand.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings` and `cargo build --locked --offline` passed.
- `cargo test --locked --offline` passed 12 deterministic tests. The live test is ignored by default and passed separately with `cargo test --locked --offline --lib live_ollama -- --ignored --nocapture`. Cargo offline mode affects dependency access, not loopback requests.
- `npm.cmd run tauri build -- --no-bundle` produced the Windows executable. `npm.cmd run tauri bundle -- --bundles msi --no-binary-patching --ci` generated the MSI using WiX 3.14.1. The flag preserved the tested executable byte for byte.
- Extracted MSI and portable ZIP payloads matched the executable and WebView2 loader by SHA-256. Windows Installer database inspection verified Start menu and desktop shortcuts. WiX Dark warned about omitted dialog references in its decompiled view. Reading the original MSI tables checked all 133 events against 217 controls with no missing control references. Installation, upgrade, uninstallation and signing remain untested.

## Build environment

The directory was initially empty, with no Git metadata. Windows 11 x64, WebView2 158.0.4370.61, Node.js 24.14.1, npm 11.11.0 and Ollama were available. Standard Rust, Visual C++ Build Tools and Windows SDK were absent. No system development tools or models were installed.

The local build used verified Rust 1.100.1 GNU-host archives and WinLibs MinGW GCC 16.2.0 under `.tools`. The redundant portable GCC default manifest was renamed to `default-manifest.o.disabled` to avoid a [known manifest collision](https://github.com/brechtsanders/winlibs_mingw/issues/299) with the Tauri resource. The final release linked without the duplicate manifest warning. The session-only environment is in `scripts/local-tools.ps1`. Build tools and caches occupy approximately 5.7 GiB across `.tools`, `src-tauri/target` and `node_modules`. They are excluded from the portable app.

Windows security blocked the NSIS helper archive before checksum verification. That plugin was not used and no protection settings were changed. The release uses Tauri's supported WiX MSI path. The MSI and portable executable are unsigned. A standard machine-wide MSI install can request elevation. No installation or change to system shortcuts was performed.

## Phase 1 boundaries at release

The app supports standard chat only. The provider implements version, tags, show, ps and chat. Model acquisition, explicit unload controls, embeddings, attachments, project indexing, automated tools, code editing, advanced operating modes and benchmarks are outside this milestone. The context budget is an estimate. Sensitive text detection is heuristic. History is stored in plaintext. See [security](SECURITY.md).

Clean-machine installer validation remains part of Phase 7.

## Repository documentation and checks

The public README now links to Windows installation, Ollama tuning, source builds,
and contribution guidance. The Windows workflow is configured to run the frontend
build and deterministic frontend and Rust checks on pushes to main and pull
requests. Windows workflow execution requires GitHub Actions.

- Local Markdown links and workflow YAML validated. Lint, TypeScript, all 11
  frontend tests, and the production frontend build passed in the Debian
  development environment. Vite reported the existing Monaco bundle size warning.
- Rust formatting passed. Clippy and Rust tests stopped before compilation of
  ATLAS because GLib development files were missing. Windows CI and live
  inference were not exercised.
