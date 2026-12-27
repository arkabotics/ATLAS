import { useLayoutEffect, type RefObject } from 'react'
import { ArrowUp, ChevronDown, RefreshCw, SlidersHorizontal, Square } from 'lucide-react'
import type { Chat } from './useChat'
import { presetName } from '../models/selection'

export function Composer({
  chat: c,
  input,
  settings,
}: {
  chat: Chat
  input: RefObject<HTMLTextAreaElement | null>
  settings: () => void
}) {
  useLayoutEffect(() => {
    const area = input.current!
    area.style.height = 'auto'
    area.style.height = area.scrollHeight + 'px'
  }, [input, c.draft])
  const limit = Math.min(c.settings.context, c.model?.details.context_length ?? Infinity)
  const estimated = Math.ceil(new TextEncoder().encode(c.draft).length / 3)
  const usage = Math.min(100, Math.max(0, (estimated * 100) / limit))
  return (
    <>
      {!c.model && !c.checking && (
        <div className="warning" role="alert">
          <span>
            {c.offline ||
              'No compatible local models. Install a chat model with Ollama and refresh.'}
          </span>
          <button disabled={c.checking} onClick={() => void c.refresh()}>
            <RefreshCw />
            Refresh
          </button>
        </div>
      )}
      {c.workspace.picks.length > 0 && (
        <div className="attachments">
          {c.workspace.picks.map((p, i) => (
            <button
              type="button"
              key={i}
              title="Remove from next message"
              onClick={() => c.workspace.setPicks(c.workspace.picks.filter((_, j) => i !== j))}
            >
              {p.label} ×
            </button>
          ))}
        </div>
      )}
      <form
        className="composer"
        onSubmit={(e) => {
          e.preventDefault()
          void c.send()
        }}
      >
        <textarea
          rows={2}
          ref={input}
          aria-label="Message"
          placeholder={c.workspace.active ? 'Ask about this project…' : 'Ask anything…'}
          value={c.draft}
          disabled={c.busy}
          onChange={(e) => c.setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault()
              void c.send()
            }
          }}
        />
        <div className="composer-tools">
          <button type="button" className="preset" title="Generation settings" onClick={settings}>
            <SlidersHorizontal />
            {presetName(c.settings)}
            <ChevronDown />
          </button>
          <button
            className="context ml-auto"
            type="button"
            onClick={settings}
            title={
              'Estimated draft size · ' +
              estimated +
              ' tokens. Context includes history, system prompt and reserved output.'
            }
          >
            <span
              style={{
                background: 'conic-gradient(var(--accent) ' + usage + '%, var(--stroke2) 0)',
              }}
            />
            {limit % 1024 === 0 ? limit / 1024 + 'K' : limit} context
          </button>
          {c.pending ? (
            <button
              className="send stop"
              type="button"
              title="Stop generation (Esc)"
              aria-label="Stop generation"
              onClick={(e) => {
                e.preventDefault()
                void c.stop()
              }}
            >
              <Square fill="currentColor" />
            </button>
          ) : (
            <button
              className="send"
              type="submit"
              aria-label="Send message"
              title="Send (Enter)"
              disabled={!c.model || !c.draft.trim() || c.busy || !c.ready || !!c.workspace.working}
            >
              <ArrowUp />
            </button>
          )}
        </div>
      </form>
    </>
  )
}
