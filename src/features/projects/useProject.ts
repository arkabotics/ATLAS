import { useState } from 'react'
import { studio, errorText } from '../../services/studio'
import type {
  FileView,
  Hit,
  Mutation,
  Picked,
  Project,
  ProjectInfo,
  Source,
} from '../../types/project'

export function useProject(onSelect: (id: number) => void) {
  const [active, setActive] = useState<Project>()
  const [projects, setProjects] = useState<ProjectInfo[]>([])
  const [choosing, choose] = useState(false)
  const [visible, show] = useState(false)
  const [working, setWorking] = useState('')
  const [error, report] = useState('')
  const [picks, setPicks] = useState<Picked[]>([])
  const [hits, setHits] = useState<Hit[]>([])
  const [editing, setEditing] = useState<{ source: Source; view: FileView }>()
  const project = active?.id ?? 0
  async function task<T>(status: string, run: () => Promise<T>) {
    if (working) return
    setWorking(status)
    report('')
    try {
      return await run()
    } catch (e) {
      report(errorText(e))
    } finally {
      setWorking('')
    }
  }
  function openLibrary() {
    show(true)
    choose(true)
    void task('Opening projects', async () => setProjects(await studio.projectList()))
  }
  function clear() {
    setActive(undefined)
    choose(false)
    show(false)
    setPicks([])
    setHits([])
    setEditing(undefined)
    report('')
  }
  async function change(action: Mutation, id = project) {
    return task(
      action.op === 'add' || action.op === 'refresh'
        ? 'Indexing local sources'
        : 'Updating project',
      async () => {
        const next = await studio.projectChange(id, action)
        setActive(next)
        if (action.op === 'create' || action.op === 'open') {
          onSelect(next.id)
          choose(false)
        }
        if (action.op === 'create' || action.op === 'brief')
          setProjects((all) => [
            ...all.filter((x) => x.id !== next.id),
            { id: next.id, name: next.name },
          ])
        setHits([])
        if (action.op !== 'flags') setPicks([])
        else if (action.archived) setPicks((items) => items.filter((p) => p.id !== action.id))
        return true
      },
    )
  }
  async function remove() {
    return task('Removing project', async () => {
      await studio.deleteProject(project)
      setProjects((list) => list.filter((p) => p.id !== project))
      clear()
      return true
    })
  }
  async function search(query: string, literal: boolean, archived: boolean) {
    return task('Searching', async () =>
      setHits(await studio.searchProject(project, query, literal, archived)),
    )
  }
  function attach(id: number, label: string, chunk: number | null = null) {
    if (picks.some((p) => p.id === id && p.chunk === chunk)) return
    if (picks.length >= 8) {
      report('Attach up to eight excerpts.')
      return
    }
    setPicks([...picks, { id, label, chunk }])
  }
  async function view(source: Source) {
    return task('Opening source', async () =>
      setEditing({ source, view: await studio.viewSource(project, source.id) }),
    )
  }
  return {
    active,
    projects,
    visible,
    show,
    working,
    error,
    report,
    picks,
    setPicks,
    hits,
    setHits,
    editing,
    setEditing,
    openLibrary,
    choosing,
    choose,
    clear,
    change,
    remove,
    search,
    attach,
    view,
  }
}
export type Workspace = ReturnType<typeof useProject>
