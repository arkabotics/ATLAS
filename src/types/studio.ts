export interface Settings {
  theme: 'dark' | 'light'
  default_model: string
  context: number
  keep_alive: number
  temperature: number
}
export interface Model {
  name: string
  size: number
  details: {
    parameter_size?: string | null
    quantization_level?: string | null
    family?: string | null
    context_length?: number | null
  }
  capabilities: string[] | null
  blocked: string | null
  loaded: boolean | null
}
export interface Catalog {
  version: string
  models: Model[]
}
export interface Conversation {
  id: string
  title: string
  updated: number
  model: string
}
export interface Metrics {
  total_duration: number | null
  load_duration: number | null
  prompt_eval_count: number | null
  prompt_eval_duration: number | null
  eval_count: number | null
  eval_duration: number | null
  done_reason: string | null
  first_token_ms: number | null
  omitted_turns: number
  context: number
}
export interface Turn {
  sources?: string[]
  id: number
  question: string
  answer: string
  model: string
  status: 'complete' | 'cancelled' | 'interrupted' | 'failed' | 'streaming'
  metrics: Metrics | null
  error: string | null
  created: number
}
export type Update = { kind: 'started'; value: number } | { kind: 'text'; value: string }
export interface Request {
  project: number | null
  picks: { id: number; chunk: number | null }[]
  request_id: string
  conversation: string
  model: string
  question: string
  confirmed_sensitive: boolean
}
