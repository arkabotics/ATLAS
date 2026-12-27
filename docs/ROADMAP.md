# Delivery gates

Each row requires working code, automated checks and an updated verification record before advancing.

| Phase | Scope and exit gate |
| --- | --- |
| 1 · Desktop foundation | Launch a native build, detect connection, discover real local models, select and switch models, stream and stop replies, render Markdown and code, reopen saved chats after restart, handle offline errors, verify builds and tests, run without a cloud dependency. |
| 2 · Workspace | Authorize a folder, index changed text using SQLite FTS5 and ripgrep, respect exclusions, explore and search files, attach selected context, edit with Monaco and manage project memory. Prove traversal, junction and symlink protections. |
| 3 · Coding agent | Add planning and read-only modes, tool registry, validated native and structured actions, approval levels, targeted diffs and checkpoints, bounded validation and command execution. Test malformed calls, races, timeout, rollback and loop limits. |
| 4 · Context and review | Add chunk ranking, pinning, summaries, provenance, reviewer and refinement passes. Test context budgets and stopping conditions. Evaluate optional local embeddings. |
| 5 · Engineering profiles | Add Verilog, SystemVerilog, RTL, FPGA, SoC, RISC-V, embedded C, STM32, C++, Python and DSP profiles. Detect optional configurable toolchains. Validate measured versus predicted results. |
| 6 · Advanced workspace | Add sequential model roles, local knowledge and citation retrieval, repeatable benchmarks, opt-in downloads and additional provider capabilities. Measure performance with identical tasks. |
| 7 · Release | Validate the Windows installer, shortcuts, migrations, backup and restore, diagnostics, signing and production documentation on clean machines. |

## Current gate

Phase 1 was rechecked before Phase 2. The v0.2.0 Project workspace is implemented and packaged. Its last outstanding boundary check is the live Windows file symlink test. The host denied fixture creation with error 1314. Reparse attribute and real directory junction tests passed. See [verification](DEVELOPMENT_STATUS.md).

The requested PCB workflow includes local PDF and DOCX extraction, revision labels, archives, basic lexical ranking, pins and source labels now. Later phases still cover deeper retrieval, agent orchestration and evaluation. Phase 3 remains pending the live symlink check. The current application supports user edits after review. It has no autonomous edits, shell execution or cloud fallback.
