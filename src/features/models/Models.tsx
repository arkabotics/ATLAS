import { useState, useRef, useEffect } from 'react'
import {
  Box,
  Check,
  ChevronDown,
  CloudOff,
  Info,
  RefreshCw,
  Server,
  SlidersHorizontal,
} from 'lucide-react'
import { Dialog } from '../../components/Dialog'
import { studio, errorText } from '../../services/studio'
import type { Model } from '../../types/studio'
import type { Chat } from '../chat/useChat'
import { label, modelSize } from './selection'
export function ModelPicker({ chat: c, manage }: { chat: Chat; manage: () => void }) {
  const [visible, setVisible] = useState(false)
  const wrapper = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!visible) return
    function click(e: PointerEvent) {
      if (!wrapper.current?.contains(e.target as Node)) setVisible(false)
    }
    function escape(e: KeyboardEvent) {
      if (e.key === 'Escape') setVisible(false)
    }
    document.addEventListener('pointerdown', click)
    document.addEventListener('keydown', escape)
    return () => {
      document.removeEventListener('pointerdown', click)
      document.removeEventListener('keydown', escape)
    }
  }, [visible])
  return (
    <div className="relative min-w-0" ref={wrapper}>
      <button
        aria-label="Select model"
        aria-expanded={visible}
        disabled={c.busy}
        className="pick"
        onClick={() => setVisible(!visible)}
      >
        <Box />
        <span className="truncate">{c.model ? label(c.model.name) : 'Select model'}</span>
        <ChevronDown />
      </button>
      {visible && (
        <div className="picker">
          <h3>Local models</h3>
          {c.catalog?.models
            .filter((m) => !m.blocked)
            .map((m) => (
              <button
                key={m.name}
                onClick={() => {
                  c.setSelection(m.name)
                  setVisible(false)
                }}
              >
                <span className="truncate">{m.name}</span>
                <small className="ml-auto">{m.details.parameter_size}</small>
                {m.name === c.model?.name && <Check />}
              </button>
            ))}
          <button
            className="manage"
            onClick={() => {
              setVisible(false)
              manage()
            }}
          >
            <SlidersHorizontal />
            Manage models
          </button>
        </div>
      )}
    </div>
  )
}
export function Models({ chat: c, close }: { chat: Chat; close: () => void }) {
  const [selected, setSelected] = useState<Model>()
  const [error, setError] = useState('')
  const [loading, setLoading] = useState(false)
  async function inspect(name: string) {
    setLoading(true)
    setError('')
    setSelected(undefined)
    try {
      setSelected(await studio.inspect(name))
    } catch (e) {
      setError(errorText(e))
    } finally {
      setLoading(false)
    }
  }
  return (
    <Dialog title="Model manager" close={close} wide>
      <div className="flex items-center justify-between gap-4">
        <p>Ollama {c.catalog?.version} · 127.0.0.1:11434</p>
        <button
          className="secondary"
          disabled={c.checking || loading}
          onClick={() => {
            setSelected(undefined)
            setError('')
            void c.refresh()
          }}
        >
          <RefreshCw className={c.checking ? 'animate-spin' : ''} />
          Refresh
        </button>
      </div>
      {c.offline && <p className="text-danger">{c.offline}</p>}
      {c.catalog?.models.length === 0 && (
        <p>No installed models. Install a chat model with Ollama and refresh.</p>
      )}
      <div className="model-list">
        {c.catalog?.models.map((m) => (
          <div key={m.name} className="model-row">
            {m.blocked ? <CloudOff /> : <Server />}
            <div className="flex-1 min-w-0">
              <b>{m.name}</b>
              <small>
                {m.blocked ??
                  [
                    modelSize(m.size),
                    m.details.parameter_size,
                    m.details.quantization_level,
                    m.loaded ? 'Loaded' : m.loaded === false ? 'Unloaded' : null,
                  ]
                    .filter(Boolean)
                    .join(' · ')}
              </small>
            </div>
            {!m.blocked && (
              <>
                <button
                  className="icon"
                  disabled={loading}
                  aria-label={'Inspect ' + m.name}
                  title="Model capabilities"
                  onClick={() => void inspect(m.name)}
                >
                  <Info />
                </button>
                <button
                  className="secondary"
                  disabled={c.busy}
                  onClick={() => {
                    c.setSelection(m.name)
                    close()
                  }}
                >
                  {m.name === c.model?.name ? (
                    <>
                      <Check />
                      Active
                    </>
                  ) : (
                    'Use'
                  )}
                </button>
              </>
            )}
          </div>
        ))}
      </div>
      {error && <p className="text-danger">{error}</p>}
      {loading && <p>Reading model metadata…</p>}
      {selected && (
        <div className="details">
          <b>{selected.name}</b>
          <p>
            {selected.details.family} ·{' '}
            {selected.details.context_length?.toLocaleString() ?? 'Unknown'} context
          </p>
          <p>{selected.capabilities?.join(' · ') || 'Capabilities unavailable'}</p>
        </div>
      )}
      <p>Only verified local chat models can receive your messages.</p>
    </Dialog>
  )
}
