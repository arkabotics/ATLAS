# ATLAS · Arkabotics AI Studio

ATLAS is a Windows desktop workspace for engineering chat with local [Ollama](https://ollama.com/) models. Use **Chat** for general questions or **Project** to ask about your own requirements, code, and design documents. The desktop app runs without an account, subscription, or separate web server.

## What you can do

- **Chat locally.** Select an installed Ollama model, stream or stop replies, and search previous conversations.
- **Work with project sources.** Import folders or files, pin important excerpts, and compare archived revisions. ATLAS shows which excerpts it supplied to the model.
- **Review edits.** Open indexed text in Monaco, inspect the diff, and approve the native save prompt. A checkpoint supports rollback while the saved version still matches.
- **Tune for your hardware.** Change context size and how long Ollama keeps the model loaded. Generation details show token counts and timings when available.

Project search uses indexed text. PDFs need a text layer, DOCX imports extract body text, and PCB support covers text design files and netlists. Check model answers and citations against your original sources.

## Quick start

1. Use **Windows 11 x64** with the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).
2. Install and start [Ollama for Windows](https://ollama.com/download/windows). Run `ollama list` to see your models. If you need a small starter model, run `ollama pull llama3.2:3b`. This downloads model weights separately from ATLAS.
3. Check [GitHub Releases](https://github.com/arkabotics/ATLAS/releases) for a Windows MSI or portable ZIP. With the ZIP, extract the entire archive before running `arkabotics.exe`. Keep `WebView2Loader.dll` beside it. If no Windows assets are available, follow the [source build guide](docs/DEVELOPMENT.md).
4. Open ATLAS, refresh the **Model manager** if necessary, select your local model, and send a short prompt. Choose **Project → New project** to start working with your own sources.

See the [Windows and Ollama guide](docs/GETTING_STARTED.md) for hardware choices, troubleshooting, upgrade notes, and a project walkthrough. Windows 11 x64 is the current desktop target. ATLAS connects to Ollama at `127.0.0.1:11434` and rejects cloud models. Chats, settings, and imported excerpts are stored in an unencrypted SQLite database under your Windows profile. See [security and local storage](docs/SECURITY.md).

## Repository layout

| Path | What lives here |
| --- | --- |
| [`src/`](src/) | React and TypeScript UI, grouped by chat, projects, editor, models, and settings |
| [`src/services/`](src/services/) | Typed interface between the UI and Tauri |
| [`src-tauri/src/`](src-tauri/src/) | Rust commands, local inference, storage, indexing, and file access |
| [`tests/`](tests/) | Frontend tests. Rust tests live alongside the native modules. |
| [`scripts/`](scripts/) | Windows developer and packaging helpers |
| [`docs/`](docs/) | User guide, development guide, architecture, and roadmap |

## Contributing

Start with the [contribution guide](CONTRIBUTING.md) and [development setup](docs/DEVELOPMENT.md). The [architecture notes](docs/ARCHITECTURE.md) explain how the UI, Rust backend, Ollama, and SQLite fit together. Check the [roadmap](docs/ROADMAP.md) before proposing a larger feature, and use [GitHub Issues](https://github.com/arkabotics/ATLAS/issues) for reproducible bugs and feature ideas.

## License status

The project license is undecided. The repository currently has no license file for the ATLAS source code. Ollama and model weights have their own terms.
