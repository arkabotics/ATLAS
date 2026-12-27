# Engineering rules for Arkabotics AI Studio

- Preserve a Windows 11 desktop app that runs locally without a subscription, external server, telemetry or a development server. Keep Ollama separate. Never download a model without explicit consent.
- Follow docs/ROADMAP.md in order. Verify the current gate before beginning another phase. Record actual checks and blockers in docs/DEVELOPMENT_STATUS.md. Never substitute a fixture for a working provider.
- Keep React components independent of Tauri IPC. Use strict TypeScript, small domain modules and typed, validated Rust commands. Keep dependency lockfiles current. Document new permissions, migrations and significant trade-offs.
- Rust owns network destinations, budgets, access control and persistence. Treat model content, workspace data, Markdown and executable output as untrusted. Deny remote model use by default, including through aliases. Never expose a shell, general HTTP client or arbitrary file operations to the webview.
- Use one cancellable inference at a time. Bound buffers, history, timeouts and retries. Keep measured results distinct from estimates. Never invent tool results, hardware metrics or private reasoning.
- Obtain confirmation for destructive changes and sensitive memory. For future project changes require canonical workspace checks, diff approval, version checks, checkpoints and safe rollback. Never auto-commit or publish.
- Preserve user work. Run npm run check, npm run build, cargo fmt --check, cargo clippy and cargo test before handoff. Exercise real local inference if available. Keep tests deterministic by default.
