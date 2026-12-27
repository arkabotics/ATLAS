import { useState } from 'react'
import { Moon, Sun } from 'lucide-react'
import type { Chat } from '../chat/useChat'
import { Dialog } from '../../components/Dialog'
import { presetName, presets } from '../models/selection'
export function SettingsPanel({ chat: c, close }: { chat: Chat; close: () => void }) {
  const [s, set] = useState(c.settings)
  const [error, setError] = useState(false)
  const [saving, setSaving] = useState(false)
  return (
    <Dialog title="Settings" close={close}>
      <form
        onSubmit={async (e) => {
          e.preventDefault()
          setSaving(true)
          if (await c.save(s)) close()
          else setError(true)
          setSaving(false)
        }}
      >
        <div className="setting">
          <label>Appearance</label>
          <div className="segments">
            {(['dark', 'light'] as const).map((t) => (
              <button
                type="button"
                key={t}
                aria-pressed={s.theme === t}
                onClick={() => set({ ...s, theme: t })}
              >
                {t === 'dark' ? <Moon /> : <Sun />}
                {t === 'dark' ? 'Dark' : 'Light'}
              </button>
            ))}
          </div>
        </div>
        <label>
          Default model
          <select
            className="field"
            value={s.default_model}
            onChange={(e) => set({ ...s, default_model: e.target.value })}
          >
            <option value="">Automatic · loaded or first local model</option>
            {s.default_model &&
              !c.catalog?.models.some((m) => m.name === s.default_model && !m.blocked) && (
                <option value={s.default_model}>{s.default_model} (unavailable)</option>
              )}
            {c.catalog?.models
              .filter((m) => !m.blocked)
              .map((m) => (
                <option key={m.name}>{m.name}</option>
              ))}
          </select>
        </label>
        <label>Performance preset</label>
        <div className="segments fill">
          {presets.map((p) => (
            <button
              key={p.name}
              type="button"
              aria-pressed={presetName(s) === p.name}
              onClick={() => set({ ...s, context: p.context, keep_alive: p.keep_alive })}
            >
              {p.name}
            </button>
          ))}
        </div>
        <div className="grid grid-cols-2 gap-4">
          <label>
            Context length
            <input
              className="field"
              type="number"
              min={1024}
              max={32768}
              required
              value={s.context || ''}
              onChange={(e) => set({ ...s, context: Number(e.target.value) })}
            />
          </label>
          <label>
            Keep alive (minutes)
            <input
              className="field"
              type="number"
              min={0}
              max={60}
              required
              value={s.keep_alive}
              onChange={(e) => set({ ...s, keep_alive: Number(e.target.value) })}
            />
          </label>
        </div>
        <p>Context is capped by the model. Set keep alive to 0 to unload after each response.</p>
        <label className="setting">
          Temperature <output>{s.temperature.toFixed(2)}</output>
        </label>
        <input
          aria-label="Temperature"
          className="w-full"
          type="range"
          min={0}
          max={2}
          step={0.05}
          value={s.temperature}
          onChange={(e) => set({ ...s, temperature: Number(e.target.value) })}
        />
        {error && <p className="text-danger">Could not save settings.</p>}
        <footer>
          <button className="secondary" type="button" onClick={close}>
            Cancel
          </button>
          <button className="primary" disabled={saving}>
            Save settings
          </button>
        </footer>
      </form>
    </Dialog>
  )
}
