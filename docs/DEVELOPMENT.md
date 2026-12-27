# Development and source builds

Use Windows 11 x64, Node.js 24 LTS with npm, stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools with a Windows SDK, and WebView2. See [Tauri’s Windows prerequisites](https://v2.tauri.app/start/prerequisites/#windows). MSI bundling also requires Windows VBScript support.

From PowerShell:

```powershell
git clone https://github.com/arkabotics/ATLAS.git
Set-Location ATLAS
npm.cmd ci
npm.cmd run tauri dev
```

Tauri starts Vite for desktop development. Start Ollama separately for inference. `npm run dev` on its own serves the frontend without the native commands. The checked-in desktop configuration uses Windows commands and MSI packaging. Frontend checks also run on Linux with Node.js 24.

## Build a Windows executable or installer

```powershell
npm.cmd run tauri build -- --no-bundle
npm.cmd run tauri bundle -- --bundles msi --no-binary-patching --ci
```

The executable is written under `src-tauri/target/release/` by default. The MSI is placed in its `bundle/msi/` subdirectory. Portable release packaging requires a matching WebView2 loader. See [the packaging script](../scripts/collect-release.ps1) for its local prerequisites and inputs.

## Run checks

From the repository root:

```powershell
npm.cmd run check
npm.cmd run build
Set-Location src-tauri
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Frontend tests exercise chat and project interactions. Rust tests cover storage, request handling, and workspace behavior. The default checks need no model downloads. For an optional inference check, run `cargo test --locked --lib live_ollama -- --ignored --nocapture --test-threads=1` from `src-tauri`. Start Ollama with at least two installed local chat models under 4 GB without the thinking capability. The optional `live_qwen_dma` check uses `qwen3.5:4b` with 8,192 tokens. No test pulls a model.

See [architecture](ARCHITECTURE.md) for component boundaries and [development status](DEVELOPMENT_STATUS.md) for previous verification and platform-specific limitations.
