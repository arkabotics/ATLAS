import { useCallback, useEffect, useRef, useState } from 'react'
import { studio, errorText } from '../../services/studio'
import { selectModel } from '../models/selection'
import { useProject } from '../projects/useProject'
import type { Catalog, Conversation, Settings, Turn } from '../../types/studio'

const defaults: Settings = {
  theme: 'dark',
  context: 4096,
  temperature: 0.4,
  default_model: '',
  keep_alive: 5,
}
// Keep normal chat and the most recently selected project independent in memory.
function useThread() {
  const [thread, setThread] = useState('')
  const [turns, setTurns] = useState<Turn[]>([])
  const [older, setOlder] = useState(false)
  const [draft, setDraft] = useState('')
  const [selection, setSelection] = useState('')
  const [omitted, setOmitted] = useState(0)
  function load(item?: Conversation, items: Turn[] = []) {
    setThread(item?.id ?? '')
    setTurns(items)
    setOlder(items.length === 30)
    setSelection(item?.model ?? '')
    setDraft('')
    setOmitted(0)
  }
  return {
    thread,
    setThread,
    turns,
    setTurns,
    older,
    setOlder,
    draft,
    setDraft,
    selection,
    setSelection,
    omitted,
    setOmitted,
    load,
  }
}
export function useChat() {
  const normal = useThread()
  const scoped = useThread()
  const lastProject = useRef<number | undefined>(undefined)
  const workspace = useProject((id) => {
    if (lastProject.current !== id) scoped.load()
    lastProject.current = id
    setIssue('')
  })
  const project = workspace.active?.id
  const [settings, setSettings] = useState(defaults)
  const [ready, setReady] = useState(false)
  const [catalog, setCatalog] = useState<Catalog>()
  const [checking, setChecking] = useState(false)
  const [offline, setOffline] = useState('')
  const {
    thread,
    setThread,
    turns,
    setTurns,
    older,
    setOlder,
    draft,
    setDraft,
    selection,
    setSelection,
    omitted,
    setOmitted,
  } = project ? scoped : normal
  const [issue, setIssue] = useState('')
  const [busy, setBusy] = useState(false)
  const [pending, setPending] = useState<Turn>()
  const [confirm, setConfirm] = useState('')
  const [revision, revise] = useState(0)
  const generation = useRef('')
  const model = selectModel(catalog?.models ?? [], selection, settings.default_model)
  const report = useCallback((err: unknown) => setIssue(errorText(err)), [])
  const reload = useCallback(() => revise((n) => n + 1), [])
  const refresh = useCallback(async () => {
    setChecking(true)
    try {
      const result = await studio.catalog()
      setCatalog(result)
      setOffline('')
    } catch (e) {
      setCatalog(undefined)
      setOffline(errorText(e))
    } finally {
      setChecking(false)
    }
  }, [])
  useEffect(() => {
    void studio
      .preferences()
      .then((p) => {
        setSettings(p)
        setReady(true)
      })
      .catch(report)
    void refresh()
  }, [refresh, report])
  async function save(prefs: Settings) {
    try {
      await studio.save(prefs)
      setSettings(prefs)
      return true
    } catch (e) {
      report(e)
      return false
    }
  }
  function leaveProject() {
    if (busy || generation.current || workspace.working) return
    workspace.clear()
    setConfirm('')
    setIssue('')
  }
  async function open(item?: Conversation, scope?: number) {
    if (
      busy ||
      generation.current ||
      workspace.working ||
      (scope !== undefined && scope !== project)
    )
      return
    if (!scope && (workspace.visible || project) && normal.thread === item?.id) {
      leaveProject()
      return
    }
    setBusy(true)
    try {
      const items = item ? await studio.turns(item.id) : []
      if (scope === undefined) {
        workspace.clear()
        normal.load(item, items)
      } else {
        scoped.load(item, items)
        workspace.setPicks([])
      }
      setIssue('')
    } catch (e) {
      report(e)
    } finally {
      setBusy(false)
    }
  }
  async function previous() {
    if (busy || !older) return
    setBusy(true)
    try {
      const page = await studio.turns(thread, turns[0]?.id)
      setTurns([...page, ...turns])
      setOlder(page.length === 30)
    } catch (e) {
      report(e)
    } finally {
      setBusy(false)
    }
  }
  async function send(input = draft, confirmed = false) {
    const question = input.trim()
    if (!model || busy || !question || generation.current || !ready || workspace.working) return
    const id = thread || crypto.randomUUID()
    const key = crypto.randomUUID()
    generation.current = key
    setBusy(true)
    setIssue('')
    setConfirm('')
    setOmitted(0)
    setPending({
      id: -1,
      question,
      answer: '',
      model: model.name,
      status: 'streaming',
      metrics: null,
      error: null,
      created: Date.now(),
    })
    setDraft('')
    let started = false
    try {
      await studio.generate(
        {
          conversation: id,
          project: project ?? null,
          picks: workspace.picks.map(({ id, chunk }) => ({ id, chunk })),
          request_id: key,
          model: model.name,
          question,
          confirmed_sensitive: confirmed,
        },
        (event) => {
          if (generation.current !== key) return
          if (event.kind === 'started') {
            started = true
            setOmitted(event.value)
            setThread(id)
            setSelection(model.name)
            reload()
          } else
            setPending((prev) => (prev ? { ...prev, answer: prev.answer + event.value } : prev))
        },
      )
      setThread(id)
      setSelection(model.name)
      const saved = await studio.turns(id)
      workspace.setPicks([])
      const last = saved.at(-1)
      setTurns(saved)
      setOlder(saved.length === 30)
      if (last?.status === 'failed') void refresh()
    } catch (e) {
      if (!started) setDraft(question)
      if (errorText(e) === 'CONFIRM_SENSITIVE') setConfirm(question)
      else {
        report(e)
        if (errorText(e).includes('Ollama') || errorText(e).includes('installed')) void refresh()
      }
    } finally {
      generation.current = ''
      setPending(undefined)
      setBusy(false)
      reload()
    }
  }
  async function stop() {
    const key = generation.current
    try {
      if (key && !(await studio.cancel(key)) && key === generation.current) {
        // Allow an immediately clicked Stop to catch the command while it is dispatching.
        await new Promise((resolve) => setTimeout(resolve, 80))
        if (key === generation.current) await studio.cancel(key)
      }
    } catch (e) {
      report(e)
    }
  }
  async function remove(item: Conversation) {
    try {
      await studio.remove(item.id)
      if (item.id === normal.thread) normal.load()
      if (item.id === scoped.thread) {
        scoped.load()
        workspace.setPicks([])
      }
      reload()
    } catch (e) {
      report(e)
    }
  }
  async function rename(item: Conversation, title: string) {
    try {
      await studio.rename(item.id, title)
      reload()
    } catch (e) {
      report(e)
    }
  }
  return {
    workspace,
    settings,
    ready,
    catalog,
    model,
    checking,
    offline,
    refresh,
    setSelection,
    revision,
    leaveProject,
    thread,
    turns,
    older,
    previous,
    draft,
    setDraft,
    issue,
    setIssue,
    busy,
    pending,
    omitted,
    confirm,
    setConfirm,
    save,
    open,
    send,
    stop,
    remove,
    rename,
  }
}
export type Chat = ReturnType<typeof useChat>
