import { memo, useLayoutEffect, useRef, useState } from 'react'
import { ArrowDown, ChevronUp, RotateCcw, SquarePen } from 'lucide-react'
import type { Chat } from './useChat'
import type { Metrics, Turn } from '../../types/studio'
import { Markdown, CopyButton } from './Markdown'
import { label } from '../models/selection'
import mark from '../../mark.svg'

function Stats({ m }: { m: Metrics }) {
  const seconds = (ns: number | null) => (ns == null ? '—' : (ns / 1e9).toFixed(2) + ' s')
  const speed =
    m.eval_count != null && m.eval_duration
      ? ((m.eval_count * 1e9) / m.eval_duration).toFixed(1) + ' tok/s'
      : null
  return (
    <details className="stats">
      <summary>
        {[speed, m.eval_count != null ? m.eval_count + ' tokens' : null, seconds(m.total_duration)]
          .filter(Boolean)
          .join(' · ')}
      </summary>
      <div>
        First visible token {m.first_token_ms ?? '—'} ms · Model load {seconds(m.load_duration)} ·
        Prompt evaluation {seconds(m.prompt_eval_duration)} · Input {m.prompt_eval_count ?? '—'}{' '}
        tokens · Context {m.context}
      </div>
    </details>
  )
}
const Response = memo(function Response({
  turn: t,
  busy,
  edit,
  retry,
  omitted,
}: {
  turn: Turn
  busy: boolean
  edit: (s: string) => void
  retry: (s: string) => void
  omitted: number
}) {
  return (
    <article>
      <div className="question">{t.question}</div>
      <div className="question-actions flex justify-end items-center">
        <button title="Edit as a new message" disabled={busy} onClick={() => edit(t.question)}>
          <SquarePen />
        </button>
        <CopyButton getText={() => t.question} />
      </div>
      <div className="response-title">
        <img src={mark} width="23" height="23" alt="" />
        {label(t.model)}
        <time>
          {new Date(t.created).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
        </time>
      </div>
      {omitted > 0 && (
        <p className="note">
          {omitted} older {omitted === 1 ? 'turn' : 'turns'} omitted due to context limits or
          project changes.
        </p>
      )}
      {t.answer && <Markdown text={t.answer} />}
      {!!t.sources?.length && (
        <details className="citations">
          <summary>Project context · {t.sources.length} included</summary>
          {t.sources.map((source, i) => (
            <div key={i}>
              [S{i + 1}] {source}
            </div>
          ))}
        </details>
      )}
      {t.status === 'streaming' && (
        <div className="generating" role="status">
          <i />
          {!t.answer ? 'Waiting for model…' : 'Generating…'}
        </div>
      )}
      {t.status === 'failed' && (
        <p role="alert" className="text-danger">
          {t.error}
        </p>
      )}
      {(t.status === 'cancelled' || t.status === 'interrupted') && (
        <p className="note">
          {t.status === 'cancelled' ? 'Generation stopped' : 'Generation interrupted'}
        </p>
      )}
      {t.metrics?.done_reason === 'length' && (
        <p className="note">Output limit reached. Ask the model to continue.</p>
      )}
      {t.status !== 'streaming' && (
        <div className="response-tools">
          {t.answer && <CopyButton getText={() => t.answer} />}
          <button
            onClick={() => retry(t.question)}
            disabled={busy}
            title="Send this prompt again as a new turn"
          >
            <RotateCcw />
          </button>
          {t.metrics && <Stats m={t.metrics} />}
        </div>
      )}
    </article>
  )
})
export function Transcript({ chat: c, edit }: { chat: Chat; edit: (s: string) => void }) {
  const scroller = useRef<HTMLDivElement>(null)
  const follow = useRef(true)
  const previousHeight = useRef(0)
  const [jump, setJump] = useState(false)
  const count = c.turns.length
  const request = c.pending?.question
  useLayoutEffect(() => {
    if (request) {
      follow.current = true
      setJump(false)
    }
  }, [request])
  useLayoutEffect(() => {
    const area = scroller.current!
    if (previousHeight.current) {
      area.scrollTop = area.scrollHeight - previousHeight.current
      previousHeight.current = 0
    } else if (follow.current) area.scrollTop = area.scrollHeight
  }, [count, c.pending, c.turns])
  return (
    <div
      className="transcript"
      ref={scroller}
      onScroll={(e) => {
        const el = e.currentTarget
        follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 65
        setJump(!follow.current)
      }}
    >
      <div className="column">
        {c.older && (
          <button
            className="secondary mx-auto"
            disabled={c.busy}
            onClick={() => {
              previousHeight.current = scroller.current!.scrollHeight
              void c.previous()
            }}
          >
            <ChevronUp />
            Earlier messages
          </button>
        )}
        {c.turns.map((t) => (
          <Response
            turn={t}
            key={t.id}
            busy={c.busy}
            edit={edit}
            retry={c.send}
            omitted={t.metrics?.omitted_turns ?? 0}
          />
        ))}
        {c.pending && (
          <Response turn={c.pending} busy edit={edit} retry={c.send} omitted={c.omitted} />
        )}
      </div>
      {jump && (
        <button
          className="jump icon"
          aria-label="Scroll to latest"
          onClick={() => {
            follow.current = true
            scroller.current!.scrollTop = scroller.current!.scrollHeight
          }}
        >
          <ArrowDown />
        </button>
      )}
    </div>
  )
}
