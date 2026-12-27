# Getting started on Windows

Follow the [quick start](../README.md#quick-start) to install ATLAS and Ollama. You can start Ollama from the Windows Start menu. If no service is running, start it with `ollama serve` in a separate terminal. Confirm the connection before opening ATLAS:

```powershell
ollama list
Invoke-RestMethod http://127.0.0.1:11434/api/version
```

## Choose a model and memory preset

ATLAS requests a context size and keep-alive time. Ollama decides where to place the model based on the GPU, drivers, available VRAM, and system RAM. Model weights, context, and other running apps all affect memory use.

| Your system | Starting point |
| --- | --- |
| CPU only or limited free memory | Try a small quantized model and **Low memory** (2,048 tokens). Start with short prompts. |
| Laptop GPU such as the maintainer’s RTX 4050 | Start with a quantized 3B-class model, such as `llama3.2:3b`, and **Low memory**. Try **Balanced** (4,096 tokens) once a short chat runs reliably. |
| More free RAM and VRAM | Start with **Balanced**. Try a larger model or **High context** (8,192 tokens) one change at a time. |

These are starting points. Performance varies by model, quantization, driver, and cooling. For GPU compatibility and driver requirements, see [Ollama’s GPU guide](https://docs.ollama.com/gpu). Use `ollama ps` while a model is active to see its reported CPU/GPU placement. The Low memory preset unloads after each request, so check during generation or switch to Balanced temporarily. For comparisons, use the same prompt and distinguish the first run, which may load the model, from the next run.

- **Slow replies or out of memory:** Use a smaller model, lower the context size, and close other GPU-heavy applications. CPU offload can increase response time.
- **Project context exceeds the budget:** Shorten the prompt or project brief, unpin sources, and attach fewer excerpts. Raise context if memory permits.
- **No models in ATLAS:** Verify that Ollama is listening on port 11434 and that `ollama list` shows an installed local chat model. Refresh the **Model manager** after installing it.
- **Offline use:** Install WebView2, Ollama, and the chosen model while online. The ATLAS package does not include those components.

## Try a project

1. Choose **Project → New project** and enter your constraints in **Requirements**.
2. Under **Sources**, import a folder or select individual documents. Label each revision and archive superseded sources. A **Link** saves an address and an excerpt you paste.
3. Search for a component, pin an excerpt for reuse, or attach a passage for a single turn. For example, ask “Compare the power rail requirements against the regulator datasheet and flag any missing evidence.”
4. Expand **Project context** beneath the reply and review the supplied excerpts. Use **Refresh index from disk** after editing files outside ATLAS.
5. Open an indexed text file to edit it. Review the diff and approve the native save prompt. **Review rollback** is available when the current file matches the saved version.

Normal chat history appears on the left. Project conversations appear in the project's **Chats** tab. Use **Chat** to return to general conversation or collapse the project sidebar to keep project context active while freeing screen space. Switching threads or projects can discard unsent drafts. Enter sends, Shift+Enter adds a newline, and Escape stops generation.

## Upgrades and local data

Close earlier copies before launching a newer build. The portable ZIP and MSI use the same default data directory, `%LOCALAPPDATA%\com.arkabotics.studio`. Close ATLAS and back up that entire directory before upgrading. Version 0.2.x migrates v0.1.0 data to schema 2 and keeps existing chats as normal conversations. Version 0.1.0 cannot open schema 2. See [storage and recovery](SECURITY.md).
