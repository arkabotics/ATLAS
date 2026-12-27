export type ProjectInfo = { id: number; name: string }
export type Root = {
  id: number
  label: string
  archived: boolean
  path: string
  single: string | null
}
export type Source = {
  id: number
  root: number | null
  path: string
  kind: 'note' | 'link' | 'pdf' | 'docx' | 'text' | 'design'
  pinned: boolean
  archived: boolean
  body: string
  link: string
  git: string | null
}
export type Project = ProjectInfo & {
  brief: string
  roots: Root[]
  sources: Source[]
  notice: string
}
export type Picked = { id: number; chunk: number | null; label: string }
export type Hit = { id: number; chunk: number; label: string; text: string; loc: string }
export type FileView = { text: string; previous: string | null; version: string }
export type Mutation =
  | { op: 'create'; name: string }
  | { op: 'open' }
  | { op: 'brief'; name: string; body: string }
  | { op: 'add'; folder: boolean }
  | { op: 'refresh' | 'remove_root' | 'remove_note'; id: number }
  | { op: 'revision'; id: number; label: string; archived: boolean }
  | { op: 'note'; id: number | null; title: string; body: string; link: string }
  | { op: 'flags'; id: number; pinned: boolean; archived: boolean }
  | { op: 'save'; id: number; version: string; body: string }
export type Action =
  | Mutation
  | { op: 'delete' | 'list' }
  | { op: 'view'; id: number }
  | { op: 'search'; query: string; literal: boolean; archived: boolean }
