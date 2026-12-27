# Arkabotics AI Studio

A Windows 11 desktop workspace for private engineering conversations with installed Ollama models. Version 0.2.2 includes separate Chat and Project controls, searchable project sources and a local text editor. No account, subscription, development server or background inference is required to use the built app.

## Run the Windows build

Close any earlier version first. Projects and chats from the regular v0.2.0 and v0.2.1 builds remain in the same local database. When upgrading directly from v0.1.0, first launch saves a backup and migrates the database to schema 2, retaining previous chats outside projects. Version 0.1.0 cannot open schema 2. Windows labeled **QA** use separate test profiles.

On this machine, open the following file in Explorer or run it in PowerShell.

```powershell
Set-Location -LiteralPath 'D:\arkabotics_ai_studio'
& '.\release\portable-0.2.2\arkabotics.exe'
```

Keep `WebView2Loader.dll` beside the executable. To move the portable build, extract the entire `release\Arkabotics-AI-Studio-0.2.2-x64-portable.zip`. The [MSI](release/Arkabotics-AI-Studio-0.2.2-x64.msi) is an alternative for a machine-wide installation with Start menu and desktop shortcuts. It can require administrator consent. Both builds are unsigned. See [checksums](release/SHA256SUMS-0.2.2.txt).

The app needs the Microsoft Edge WebView2 Runtime. This Windows 11 machine already has it. On another machine the MSI may download the WebView2 bootstrapper if the runtime is absent. For offline use provision the runtime, [Ollama](https://ollama.com/) and local model weights in advance. Neither distribution includes models or Ollama.

1. Start Ollama from the Windows Start menu. If its desktop service is stopped, `ollama serve` also starts a server. Run `ollama list` to check your installed models.
2. Open Studio, select a local model at top left and type your message. Press Enter to send, Shift+Enter for a newline and Escape to stop. Chat history is saved locally. Avoid including credentials.
3. Use **Model manager** to refresh the connection and inspect size, quantization, loaded state and capabilities. Cloud aliases are unavailable for chat. To change the model between turns, select another model from the header.
4. Use **Settings** to choose the default model, theme, context size, temperature and keep-alive duration. Low memory uses 2,048 tokens and unloads after each request. Balanced uses 4,096 and five minutes. High context uses 8,192 and two minutes. These are requests to Ollama, which manages actual memory placement.
5. Press Ctrl+N for a new conversation or Ctrl+K to search titles and message text. Hover over a chat and use the three-dot menu to rename or delete it. Editing or resending a prompt creates a new turn and preserves the earlier exchange.

If the model runs out of memory, switch to a smaller model and Low memory. If a request exceeds the input budget, shorten it or raise the context length. The composer ring estimates only the current draft. Expand the generation statistics under a response for measured counts and times when available.

## Switch between Chat and Project

- **Chat** answers directly from the local model’s knowledge and the current conversation. It does not retrieve project material or require sources, a brief or citation labels. Normal conversations and their search stay on the left. Select a title there to leave a project and open that chat directly. **New chat** and Ctrl+N start a normal chat.
- **Project** opens the project library on the right. Select a project to use its requirements and sources. The assistant can ask for a specific missing document or detail when needed for a project decision. General questions still work without files. Its **Chats** tab lets you find previous conversations or start a **New project chat**. Press **Project** again to browse the library.
- **Chat**, **×** and **Leave project** return to the normal conversation and draft, clearing project attachments. To keep chatting with project sources while using more screen space, click the sidebar collapse icon beside **×**. Click the active project name at the top to show the sidebar again.
- Studio keeps the normal draft and the last project's draft in memory while you switch between them. Starting a new conversation, opening another saved thread in that mode, switching to a different project or exiting Studio can discard an unsent draft. Stop a running generation before changing modes.

## Use Project for a PCB redesign

1. Choose **Project** beside the model picker, then **New project**. Open **Requirements** and write the constraints for every question. Attach the full specification as a source.
2. Under **Sources**, add one **Folder** per board revision. Click an import name to label it. Use the archive icon on superseded boards and datasheets. All new imports are current until you archive them. Keep distinct versions at separate paths. Refreshing one path replaces its indexed snapshot.
3. Use **Files** for individual PDFs, DOCX requirements, BOMs, code, KiCad files and text netlists. Use **Link** to save an HTTP(S) bookmark and paste an excerpt. Studio never downloads the page. In **Memory** you can edit and archive notes or copy the brief, notes and links as JSON.
4. Pin a critical source to include one excerpt every turn. In **Search**, look up a component or use **Exact text** for a literal match. Check **Include archive** and attach a specific old passage for a one-turn comparison. Expand **Project context** under the reply to inspect which sources were supplied. Verify technical claims against the originals.
5. Try asking “Compare the current power rail against the regulator datasheet. Cite the page for each limit and flag missing evidence.” A new chat inside the project retains its sources. Choose **Chat** for ordinary chat. Reopen a saved project from **Project** after restarting.
6. Use **Refresh index from disk** after external changes. The assistant reads the last successful index. Check skipped counts and any errors. Open a current text file to edit it in Monaco. Review the diff and approve the native save prompt. Reopen it for **Review rollback** when the saved version still matches.

Project chat retrieves excerpts within the context window. Search is lexical. Older messages remain visible, but changes to the sources or brief start a new context. Turns with manual attachments are excluded from later prompts. If required text will not fit, shorten the brief, unpin sources or increase context.

PDFs need a text layer. DOCX imports use body text. Tables, graphics and reading order may be lost. PCB support covers text and net data only. There is no graphical PCB viewer, electrical verification, OCR or binary CAD parser. Regular UTF-8 files are limited to 1 MiB. Selected text design formats allow 8 MiB with read-only access above 1 MiB. PDF and DOCX inputs allow 24 MiB each with additional extraction limits. See [security and local storage](docs/SECURITY.md) before importing confidential files.

## Development

Use [Tauri's Windows prerequisites](https://v2.tauri.app/start/prerequisites/) for a fresh checkout. Choose Windows 11 x64, Node.js 24 LTS, npm, stable Rust with the MSVC host, Microsoft C++ Build Tools with the Desktop development with C++ workload and Windows SDK, and WebView2. MSI builds also require Windows VBScript support. Dependency resolution and first-time build tool downloads require a network connection.

This checkout includes an ignored, workspace-only GNU toolchain because the system compiler and Windows SDK were absent. To use it, run the following line once per PowerShell session from this folder. Skip the line on machines with the standard MSVC environment.

```powershell
. .\scripts\local-tools.ps1
```

For development, install locked dependencies and let Tauri manage Vite.

```powershell
npm.cmd ci
npm.cmd run tauri dev
```

To rebuild the standalone app, MSI and portable folder, close any running build from the target directory first.

```powershell
npm.cmd run tauri build -- --no-bundle
npm.cmd run tauri bundle -- --bundles msi --no-binary-patching --ci
.\scripts\collect-release.ps1
```

The executable is built in `src-tauri\target\release` by default. This release used `$env:CARGO_TARGET_DIR = Join-Path $PWD 'src-tauri\target\phase2'` before the build commands to avoid a running v0.1.0 build. The collection script copies the release files to `release\` and writes SHA-256 checksums. The portable application can be launched without running any of the build commands.

## Verification

```powershell
npm.cmd run check
npm.cmd run build
Set-Location src-tauri
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --lib live_ollama -- --ignored --nocapture --test-threads=1
Set-Location ..
```

The `live_ollama` tests explicitly use live Ollama. The adapter test selects two installed local chat models below 4 GB without the thinking capability and asks each a short engineering question sequentially with zero keep-alive. The project test verifies that a real model returns a synthetic project codename and Studio stores the source label. The adapter test fails if fewer than two models qualify. The regular tests use temporary databases and local HTTP fixtures. No test pulls a model.

For an optional Chat versus Project regression check, run `cargo test --locked --lib live_qwen_dma -- --ignored --nocapture` from `src-tauri` with `qwen3.5:4b` already installed. It uses a private in-memory database and an 8,192-token context.

See [status](docs/DEVELOPMENT_STATUS.md), [architecture](docs/ARCHITECTURE.md), [security](docs/SECURITY.md), [roadmap](docs/ROADMAP.md) and [engineering rules](AGENTS.md).
