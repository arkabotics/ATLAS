import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react'
import { FolderOpen, LockKeyhole, MessageSquare, Moon, PanelRightOpen, Sun, X } from 'lucide-react'
import { ProjectPanel } from './features/projects/ProjectPanel'
import './styles/projects.css'
import { Sidebar, type Panel } from './components/Sidebar'
import { Dialog } from './components/Dialog'
import { useChat } from './features/chat/useChat'
import { Composer } from './features/chat/Composer'
import { Suggestions, Wave } from './features/chat/Welcome'
import { ModelPicker, Models } from './features/models/Models'
import { SettingsPanel } from './features/settings/Settings'

const Transcript = lazy(() =>
  import('./features/chat/Transcript').then((m) => ({ default: m.Transcript })),
)
export default function App() {
  const c = useChat()
  const [panel, show] = useState<Panel>(null)
  const [collapsed, collapse] = useState(() => window.innerWidth < 960)
  const search = useRef<HTMLInputElement>(null)
  const input = useRef<HTMLTextAreaElement>(null)
  const w = c.workspace
  const inProject = !!w.active || w.visible
  const library = w.visible && !w.active
  const switchingDisabled = c.busy || !!w.working
  const home = !c.pending && !c.turns.length
  const close = () => show(null)
  const focus = () => requestAnimationFrame(() => input.current?.focus())
  function start() {
    if (!switchingDisabled) {
      void c.open()
      focus()
    }
  }
  const setDraft = c.setDraft
  const edit = useCallback(
    (text: string) => {
      setDraft(text)
      focus()
    },
    [setDraft],
  )
  useEffect(() => {
    function shortcut(e: KeyboardEvent) {
      if (document.querySelector('dialog[open]')) return
      if (e.ctrlKey && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        collapse(false)
        requestAnimationFrame(() => search.current?.focus())
      } else if (e.ctrlKey && e.key.toLowerCase() === 'n') {
        e.preventDefault()
        if (!c.busy && !c.workspace.working) {
          void c.open()
          focus()
        }
      } else if (e.key === 'Escape' && c.pending) void c.stop()
    }
    window.addEventListener('keydown', shortcut)
    return () => window.removeEventListener('keydown', shortcut)
  }, [c])
  const dark = c.settings.theme === 'dark'
  return (
    <div
      className={'studio ' + (c.workspace.visible ? 'with-project' : '')}
      data-theme={c.settings.theme}
    >
      <Sidebar
        chat={c}
        show={show}
        collapsed={collapsed}
        toggle={() => collapse(!collapsed)}
        searchRef={search}
        start={start}
      />
      <main>
        <header className="top">
          <ModelPicker chat={c} manage={() => show('models')} />
          <div className="mode-switch" role="group" aria-label="Workspace mode">
            <button
              className="chat-toggle"
              aria-pressed={!inProject}
              disabled={switchingDisabled}
              onClick={() => {
                if (inProject) c.leaveProject()
                focus()
              }}
            >
              <MessageSquare /> Chat
            </button>
            <button
              className="project-toggle"
              aria-pressed={inProject}
              disabled={switchingDisabled}
              onClick={w.openLibrary}
            >
              <FolderOpen /> Project
            </button>
          </div>
          {w.active && (
            <button
              className="active-project"
              title={'Show project sidebar · ' + w.active.name}
              disabled={switchingDisabled}
              onClick={() => {
                w.choose(false)
                w.show(true)
              }}
            >
              {!w.visible && <PanelRightOpen />}
              <span className="truncate">{w.active.name}</span>
            </button>
          )}
          <div className="ml-auto flex items-center gap-3">
            <button
              className={
                'connection ' + (c.checking ? 'checking' : c.catalog ? 'online' : 'offline')
              }
              title="Open model manager"
              onClick={() => show('models')}
            >
              <i />
              {c.checking ? 'Connecting' : c.catalog ? 'Ollama connected' : 'Ollama offline'}
            </button>
            <span className="divider" />
            <button
              className="icon"
              title={dark ? 'Switch to light theme' : 'Switch to dark theme'}
              aria-label="Toggle theme"
              onClick={() => void c.save({ ...c.settings, theme: dark ? 'light' : 'dark' })}
            >
              {dark ? <Sun /> : <Moon />}
            </button>
          </div>
        </header>
        {c.issue && (
          <div className="warning banner" role="alert">
            {c.issue}
            <button className="icon" aria-label="Dismiss" onClick={() => c.setIssue('')}>
              <X />
            </button>
          </div>
        )}
        {library ? (
          <div className="welcome">
            <div className="column hero">
              <Wave />
              <h1>Choose a project</h1>
              <p>Select or create a project in the right sidebar.</p>
            </div>
          </div>
        ) : (
          <>
            {!home && (
              <Suspense fallback={<div className="flex-1" />}>
                <Transcript key={c.turns.length ? c.thread : 'new'} chat={c} edit={edit} />
              </Suspense>
            )}
            <div className={home ? 'welcome' : 'dock'}>
              <div className="column">
                {home && (
                  <div className={w.active ? 'hero' : 'hero chat-hero'}>
                    {w.active && <Wave />}
                    <h1>{w.active?.name ?? 'How can I help?'}</h1>
                    {w.active && <p>Project chat · Relevant sources are included automatically.</p>}
                  </div>
                )}
                <Composer chat={c} input={input} settings={() => show('settings')} />
                {home &&
                  (c.workspace.active ? (
                    <div className="project-prompts">
                      {[
                        'Summarize the design requirements',
                        'Review the current revision',
                        'Flag conflicts in the datasheets',
                      ].map((t) => (
                        <button
                          key={t}
                          onClick={() =>
                            edit(t + ' and cite the project sources. Identify missing evidence.')
                          }
                        >
                          {t}
                        </button>
                      ))}
                    </div>
                  ) : (
                    <Suggestions choose={edit} />
                  ))}
              </div>
            </div>
          </>
        )}
        <div className="privacy">
          <LockKeyhole />
          Chats are saved on this device
        </div>
      </main>
      {c.workspace.visible && <ProjectPanel chat={c} />}
      {panel === 'settings' && <SettingsPanel chat={c} close={close} />}
      {panel === 'models' && <Models chat={c} close={close} />}
      {c.confirm && (
        <Dialog title="Save potentially sensitive text?" close={() => c.setConfirm('')}>
          <p>
            This message may contain a credential. Sending it saves the text in unencrypted local
            history. Remove any secrets before continuing.
          </p>
          <footer>
            <button className="secondary" onClick={() => c.setConfirm('')}>
              Edit message
            </button>
            <button className="primary" onClick={() => void c.send(c.confirm, true)}>
              Save and send
            </button>
          </footer>
        </Dialog>
      )}
    </div>
  )
}
