import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import type { Action, FileView, Hit, Mutation, Project, ProjectInfo } from '../types/project'
import type { Catalog, Conversation, Model, Request, Settings, Turn, Update } from '../types/studio'

function call<T>(command: string, args?: Record<string, unknown>) {
  if (!isTauri())
    return Promise.reject<T>(new Error('Open the desktop app to use local models and history.'))
  return invoke<T>(command, args)
}
const workspace = <T>(project: number, action: Action) => call<T>('workspace', { project, action })
export const studio = {
  projectList: () => workspace<ProjectInfo[]>(0, { op: 'list' }),
  projectChange: (id: number, action: Mutation) => workspace<Project>(id, action),
  searchProject: (id: number, query: string, literal: boolean, archived: boolean) =>
    workspace<Hit[]>(id, { op: 'search', query, literal, archived }),
  viewSource: (project: number, id: number) => workspace<FileView>(project, { op: 'view', id }),
  deleteProject: (project: number) => workspace<null>(project, { op: 'delete' }),
  catalog: () => call<Catalog>('catalog'),
  inspect: (name: string) => call<Model>('inspect', { name }),
  preferences: () => call<Settings>('preferences'),
  save: (settings: Settings) => call<void>('save_preferences', { settings }),
  list: (query: string, offset = 0, project?: number) =>
    call<Conversation[]>('conversations', { query, offset, project: project ?? null }),
  turns: (id: string, before?: number) => call<Turn[]>('turns', { id, before: before ?? null }),
  remove: (id: string) => call<void>('remove', { id }),
  rename: (id: string, title: string) => call<void>('rename', { id, title }),
  cancel: (key: string) => call<boolean>('cancel', { key }),
  generate: (request: Request, onUpdate: (event: Update) => void) => {
    const updates = new Channel<Update>()
    updates.onmessage = onUpdate
    return call<void>('generate', { request, updates })
  },
}
export const errorText = (reason: unknown) =>
  reason instanceof Error ? reason.message : String(reason)
