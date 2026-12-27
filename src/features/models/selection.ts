import type { Model, Settings } from '../../types/studio'
export const presets = [
  { name: 'Low memory', context: 2048, keep_alive: 0 },
  { name: 'Balanced', context: 4096, keep_alive: 5 },
  { name: 'High context', context: 8192, keep_alive: 2 },
]
export function presetName(prefs: Settings) {
  return (
    presets.find((p) => p.context === prefs.context && p.keep_alive === prefs.keep_alive)?.name ??
    'Custom'
  )
}
export function selectModel(models: Model[], preferred: string, defaultName: string) {
  const local = models.filter((m) => !m.blocked)
  return (
    local.find((m) => m.name === preferred) ??
    local.find((m) => m.name === defaultName) ??
    local.find((m) => m.loaded) ??
    local[0]
  )
}
export function modelSize(bytes: number) {
  return bytes > 0 ? (bytes / 1e9).toFixed(2) + ' GB' : 'Size unavailable'
}
export function label(name: string) {
  return name.replace(/:latest$/, '')
}
