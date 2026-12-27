# Contributing to ATLAS

Small fixes, documentation improvements, and reports with clear repro steps are welcome. For larger changes, open an issue first and check the [roadmap](docs/ROADMAP.md) so we can agree on where the work fits.

1. Fork the repository, create a branch for your change, and follow the [development guide](docs/DEVELOPMENT.md).
2. Keep each pull request focused. Preserve the local-only inference model and put access checks in Rust. See the [engineering rules](AGENTS.md) and [architecture](docs/ARCHITECTURE.md).
3. Run the checks in the development guide. If a platform requirement prevents a check, identify it in your pull request.
4. Describe the problem, the behavior after your change, and how you verified it. For UI changes, add screenshots using sample data.

For a bug, include your ATLAS version, Windows version, and reproduction steps. If inference is involved, include the Ollama version, model tag, hardware, and context preset. Use synthetic text and sample files in public issues. For vulnerabilities, follow the [security policy](SECURITY.md).
