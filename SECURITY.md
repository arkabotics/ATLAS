# Reporting a vulnerability

Use [GitHub’s private vulnerability reporting form](https://github.com/arkabotics/ATLAS/security/advisories/new) if it is enabled. Otherwise, contact the repository maintainer privately before sharing details.

Include the affected version, operating system, impact, and steps to reproduce using sample data. Keep credentials, personal chats, and private project files out of reports.

## Before sharing a checkout

Copy source files through Git. Keep your local app profile, Ollama model files, signing keys, and private project sources outside the repository. ATLAS uses an unencrypted local database and can store imported excerpts, paths, chats, and editor checkpoints in it. Use synthetic examples for documentation and tests.

ATLAS talks to your local Ollama instance and needs no API key. If you add a credential to a development tool, use its local configuration or GitHub Actions secrets. Check filenames with `git status --short` and review `git diff --cached` before committing. Ignore rules only apply to untracked files.

See [security boundaries and local storage](docs/SECURITY.md) for the threat model, backup guidance, and data handling.
