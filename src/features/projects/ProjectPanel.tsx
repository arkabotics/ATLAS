import { lazy, Suspense, useState } from 'react'
import {
  Archive,
  ArchiveRestore,
  ArrowLeft,
  BookOpen,
  Check,
  ChevronDown,
  Copy,
  FileCode2,
  FilePlus2,
  FileText,
  Folder,
  FolderPlus,
  FolderOpen,
  Layers3,
  Link2,
  LoaderCircle,
  NotebookPen,
  PanelRightClose,
  Paperclip,
  Pencil,
  Pin,
  PinOff,
  Plus,
  RefreshCw,
  Search,
  Settings2,
  Trash2,
  X,
} from 'lucide-react'
import { ChatHistory } from '../../components/ChatHistory'
import { Dialog } from '../../components/Dialog'
import type { Chat } from '../chat/useChat'
import type { Workspace } from './useProject'
import type { Root, Source } from '../../types/project'
const Editor = lazy(() => import('../editor/Editor'))
type Form = { kind: 'new' | 'brief' | 'note' | 'link' | 'revision'; source?: Source; root?: Root }
export function ProjectPanel({ chat }: { chat: Chat }) {
  const w = chat.workspace
  const p = w.active
  const [tab, setTab] = useState<'Sources' | 'Search' | 'Memory' | 'Chats'>('Sources')
  const [form, setForm] = useState<Form>()
  const { choosing, choose } = w
  const [archive, showArchive] = useState(false)
  const [copied, copy] = useState(false)
  const disabled = chat.busy || !!w.working
  function reset() {
    setTab('Sources')
    choose(false)
    showArchive(false)
  }
  async function open(id: number) {
    if (id === p?.id) choose(false)
    else if (await w.change({ op: 'open' }, id)) reset()
  }
  const roots = p?.roots.filter((r) => r.archived === archive) ?? []
  const notes = p?.sources.filter((s) => s.root === null) ?? []
  return (
    <section className="projects" aria-label="Project workspace">
      <header>
        <Layers3 /> <b>Project</b>
        <button
          className="icon ml-auto"
          disabled={disabled}
          title="New project"
          onClick={() => setForm({ kind: 'new' })}
        >
          <Plus />
        </button>
        {p && (
          <button
            className="icon"
            title="Hide sidebar and stay in project"
            disabled={disabled}
            onClick={() => w.show(false)}
          >
            <PanelRightClose />
          </button>
        )}
        <button
          className="icon"
          title="Close project and return to Chat"
          disabled={disabled}
          onClick={chat.leaveProject}
        >
          <X />
        </button>
      </header>
      <div className="project-scroll">
        {w.working && (
          <div className="progress" role="status">
            <LoaderCircle className="animate-spin" />
            {w.working}…
          </div>
        )}
        {!form && !w.editing && w.error && (
          <div className="warning" role="alert">
            {w.error}
            <button onClick={() => w.report('')}>
              <X />
            </button>
          </div>
        )}
        <fieldset disabled={disabled}>
          {!p || choosing ? (
            <div className="project-list">
              {p && (
                <button className="nav" onClick={() => choose(false)}>
                  <ArrowLeft />
                  Back to {p.name}
                </button>
              )}
              <div className="project-intro">
                <FolderOpen />
                <h2>Project library</h2>
                <p>
                  Keep design files, datasheets, decisions and chats together. Only this project’s
                  sources are used in its chats.
                </p>
              </div>
              <button className="primary w-full" onClick={() => setForm({ kind: 'new' })}>
                <Plus />
                New project
              </button>
              {w.projects.map((info) => (
                <button className="project-row" key={info.id} onClick={() => void open(info.id)}>
                  <Folder />
                  <strong>{info.name}</strong>
                  {info.id === p?.id && <Check />}
                </button>
              ))}
            </div>
          ) : (
            <>
              <div className="project-name">
                <button onClick={() => choose(true)} title="Switch project">
                  <FolderOpen />
                  <span className="truncate">{p.name}</span>
                  <ChevronDown />
                </button>
                <button
                  className="icon"
                  title="Project settings and requirements"
                  onClick={() => setForm({ kind: 'brief' })}
                >
                  <Settings2 />
                </button>
              </div>
              <button className="brief" onClick={() => setForm({ kind: 'brief' })}>
                <span>
                  <BookOpen />
                  Requirements
                  <Pencil className="ml-auto" />
                </span>
                <p>{p.brief || 'Add objectives, limits and design constraints for every chat.'}</p>
              </button>
              <nav className="project-tabs">
                {(['Sources', 'Search', 'Memory', 'Chats'] as const).map((t) => (
                  <button key={t} aria-pressed={tab === t} onClick={() => setTab(t)}>
                    {t}
                  </button>
                ))}
              </nav>
              {tab === 'Sources' && (
                <>
                  <div className="project-actions">
                    <button
                      className="secondary"
                      title="Add local files"
                      onClick={() => void w.change({ op: 'add', folder: false })}
                    >
                      <FilePlus2 />
                      Files
                    </button>
                    <button
                      className="secondary"
                      title="Index a folder"
                      onClick={() => void w.change({ op: 'add', folder: true })}
                    >
                      <FolderPlus />
                      Folder
                    </button>
                    <button className="secondary" onClick={() => setForm({ kind: 'link' })}>
                      <Link2 />
                      Link
                    </button>
                  </div>
                  {p.notice && (
                    <p className="import-status" role="status">
                      {p.notice}
                    </p>
                  )}
                  <div className="shelf">
                    <button aria-pressed={!archive} onClick={() => showArchive(false)}>
                      Current · {p.roots.filter((r) => !r.archived).length}
                    </button>
                    <button aria-pressed={archive} onClick={() => showArchive(true)}>
                      Archive · {p.roots.filter((r) => r.archived).length}
                    </button>
                  </div>
                  {!roots.length && (
                    <p className="explain">
                      {archive
                        ? 'Archived imports stay out of automatic retrieval. Attach an excerpt to compare an earlier version.'
                        : 'Add a folder per PCB revision, or select PDF, DOCX, KiCad and text files. Use the revision controls to archive older versions.'}
                    </p>
                  )}
                  {roots.map((root) => (
                    <div className="import" key={root.id}>
                      <div className="import-head">
                        <button
                          title={root.path}
                          onClick={() => setForm({ kind: 'revision', root })}
                        >
                          {root.single ? <FileText /> : <Folder />}
                          <span className="truncate">{root.label}</span>
                          <Pencil />
                        </button>
                        <button
                          className="icon"
                          title="Refresh index from disk"
                          onClick={() => void w.change({ op: 'refresh', id: root.id })}
                        >
                          <RefreshCw />
                        </button>
                        <button
                          className="icon"
                          title={archive ? 'Restore revision' : 'Archive revision'}
                          onClick={() =>
                            void w.change({
                              op: 'revision',
                              id: root.id,
                              label: root.label,
                              archived: !archive,
                            })
                          }
                        >
                          {archive ? <ArchiveRestore /> : <Archive />}
                        </button>
                      </div>
                      <details open={root.single !== null || roots.length === 1}>
                        <summary>
                          {p.sources.filter((s) => s.root === root.id).length} indexed files
                        </summary>
                        <FileTree
                          items={p.sources.filter((s) => s.root === root.id)}
                          w={w}
                          root={root}
                        />
                      </details>
                    </div>
                  ))}
                  {notes
                    .filter((n) => n.kind === 'link')
                    .map((n) => (
                      <Note key={n.id} n={n} w={w} edit={setForm} />
                    ))}
                </>
              )}
              {tab === 'Chats' && (
                <div className="project-history">
                  <button
                    className="secondary w-full"
                    onClick={() => void chat.open(undefined, p.id)}
                  >
                    <Plus /> New project chat
                  </button>
                  <ChatHistory key={p.id} chat={chat} project={p.id} />
                </div>
              )}
              {tab === 'Search' && <Find w={w} />}
              {tab === 'Memory' && (
                <>
                  <div className="project-actions">
                    <button className="secondary" onClick={() => setForm({ kind: 'note' })}>
                      <NotebookPen />
                      Add note
                    </button>
                    <button
                      className="secondary"
                      title="Copy requirements, notes and links as JSON"
                      onClick={async () => {
                        try {
                          await navigator.clipboard.writeText(
                            JSON.stringify({ name: p.name, brief: p.brief, notes }, null, 2),
                          )
                          copy(true)
                          setTimeout(() => copy(false), 1800)
                        } catch {
                          w.report('Clipboard unavailable.')
                        }
                      }}
                    >
                      <Copy />
                      {copied ? 'Copied' : 'Export JSON'}
                    </button>
                  </div>
                  <p className="explain">
                    Pin a note or source to include an excerpt every time. Other notes are retrieved
                    by relevance.
                  </p>
                  {notes.map((n) => (
                    <Note key={n.id} n={n} w={w} edit={setForm} />
                  ))}
                </>
              )}
            </>
          )}
        </fieldset>
      </div>
      {p && (
        <footer>
          <button disabled={disabled} onClick={chat.leaveProject}>
            <ArrowLeft />
            Leave project
          </button>
          <small>{p.sources.length} sources</small>
        </footer>
      )}
      {form && (
        <ProjectForm
          form={form}
          w={w}
          close={() => {
            setForm(undefined)
            w.report('')
          }}
          reset={reset}
        />
      )}
      {w.editing && (
        <Suspense fallback={<div className="progress">Loading local editor…</div>}>
          <Editor w={w} doc={w.editing} theme={chat.settings.theme} />
        </Suspense>
      )}
    </section>
  )
}
function Note({ n, w, edit }: { n: Source; w: Workspace; edit: (f: Form) => void }) {
  return (
    <div className="note-card">
      <div className="file-row">
        <button onClick={() => edit({ kind: n.link ? 'link' : 'note', source: n })}>
          {n.link ? <Link2 /> : <FileText />}
          <span className="truncate">{n.path}</span>
        </button>
        <Controls s={n} w={w} archived={false} />
        <button
          className="icon"
          title={n.archived ? 'Restore' : 'Archive'}
          onClick={() =>
            void w.change({ op: 'flags', id: n.id, pinned: false, archived: !n.archived })
          }
        >
          {n.archived ? <ArchiveRestore /> : <Archive />}
        </button>
      </div>
      <p>
        {n.archived ? 'Archived · ' : ''}
        {n.body || n.link}
      </p>
    </div>
  )
}
function Controls({ w, s, archived }: { w: Workspace; s: Source; archived: boolean }) {
  const chosen = w.picks.some((p) => p.id === s.id)
  return (
    <>
      {!archived && !s.archived && (
        <button
          className={'icon ' + (s.pinned ? 'marked' : '')}
          title={s.pinned ? 'Unpin' : 'Pin for every message'}
          onClick={() =>
            void w.change({ op: 'flags', id: s.id, pinned: !s.pinned, archived: false })
          }
        >
          {s.pinned ? <PinOff /> : <Pin />}
        </button>
      )}
      <button
        className="icon"
        title="Attach most relevant excerpt to next message"
        onClick={() => {
          const root = w.active?.roots.find((r) => r.id === s.root)
          const label = root ? (root.single ? root.label : root.label + '/' + s.path) : s.path
          w.attach(s.id, (archived || s.archived ? '[Archived] ' : '') + label)
        }}
      >
        {chosen ? <Check /> : <Paperclip />}
      </button>
    </>
  )
}
function FileTree({
  items,
  w,
  root,
  prefix = '',
}: {
  items: Source[]
  w: Workspace
  root: Root
  prefix?: string
}) {
  const groups = new Map<string, Source[]>()
  const leaves = items.filter((s) => {
    const local = s.path.slice(prefix.length)
    const part = local.split('/')[0]!
    if (!local.includes('/')) return true
    if (!groups.has(part)) groups.set(part, [])
    groups.get(part)!.push(s)
    return false
  })
  return (
    <div className="file-tree">
      {[...groups].map(([name, rows]) => (
        <details key={name}>
          <summary>{name}/</summary>
          <FileTree root={root} items={rows} w={w} prefix={prefix + name + '/'} />
        </details>
      ))}
      {leaves.map((s) => (
        <div className="file-row" key={s.id}>
          <button title={s.path} onClick={() => void w.view(s)}>
            {s.kind === 'text' ? <FileCode2 /> : <FileText />}
            <span className="truncate">{s.path.slice(prefix.length)}</span>
            {s.git && <small title={s.git}>{s.git === 'Untracked' ? 'U' : 'M'}</small>}
          </button>
          <Controls w={w} s={s} archived={root.archived} />
        </div>
      ))}
    </div>
  )
}
function Find({ w }: { w: Workspace }) {
  const [q, set] = useState('')
  const [literal, exact] = useState(false)
  const [archived, include] = useState(false)
  const [searched, done] = useState(false)
  const names = w
    .active!.sources.filter(
      (s) =>
        q.trim() &&
        s.path.toLowerCase().includes(q.toLowerCase()) &&
        (archived || (!s.archived && !w.active!.roots.find((r) => r.id === s.root)?.archived)),
    )
    .slice(0, 30)
  return (
    <form
      className="find"
      onSubmit={(e) => {
        e.preventDefault()
        done(true)
        void w.search(q, literal, archived)
      }}
    >
      <div>
        <input
          className="field"
          autoFocus
          required
          placeholder="Filename, part number or phrase"
          value={q}
          onChange={(e) => {
            set(e.target.value)
            done(false)
            w.setHits([])
          }}
        />
        <button className="primary" title="Search sources">
          <Search />
        </button>
      </div>
      <label>
        <input
          type="checkbox"
          checked={literal}
          onChange={(e) => {
            exact(e.target.checked)
            done(false)
          }}
        />{' '}
        Exact text
      </label>
      <label>
        <input
          type="checkbox"
          checked={archived}
          onChange={(e) => {
            include(e.target.checked)
            done(false)
          }}
        />{' '}
        Include archive
      </label>
      {names.map((s) => (
        <button type="button" className="project-row" key={s.id} onClick={() => void w.view(s)}>
          <FileText />
          <span className="truncate">{s.path}</span>
        </button>
      ))}
      {searched && !w.working && !w.hits.length && !names.length && (
        <p className="explain">No matches in the selected sources.</p>
      )}
      {searched &&
        w.hits.map((hit) => (
          <section className="hit" key={hit.chunk}>
            <strong>
              {hit.label} · {hit.loc}
            </strong>
            <p>{hit.text}</p>
            <button
              type="button"
              onClick={() => w.attach(hit.id, hit.label + ' · ' + hit.loc, hit.chunk)}
            >
              <Paperclip />
              {w.picks.some((p) => p.chunk === hit.chunk) ? 'Attached' : 'Attach excerpt'}
            </button>
          </section>
        ))}
    </form>
  )
}
function ProjectForm({
  form: f,
  w,
  close,
  reset,
}: {
  form: Form
  w: Workspace
  close: () => void
  reset: () => void
}) {
  const s = f.source,
    r = f.root
  const [title, set] = useState(s?.path ?? r?.label ?? (f.kind === 'brief' ? w.active!.name : ''))
  const [body, write] = useState(s?.body ?? (f.kind === 'brief' ? w.active!.brief : ''))
  const [link, url] = useState(s?.link ?? '')
  const titles = {
    new: 'New project',
    brief: 'Project settings',
    revision: 'Revision settings',
    link: 'Reference link',
    note: 'Project memory',
  }
  async function save() {
    const ok = await w.change(
      f.kind === 'new'
        ? { op: 'create', name: title }
        : f.kind === 'brief'
          ? { op: 'brief', name: title, body }
          : r
            ? { op: 'revision', id: r.id, label: title, archived: r.archived }
            : { op: 'note', id: s?.id ?? null, title, body, link },
    )
    if (ok) {
      if (f.kind === 'new') reset()
      close()
    }
  }
  return (
    <Dialog title={titles[f.kind]} close={close}>
      <form
        onSubmit={(e) => {
          e.preventDefault()
          void save()
        }}
      >
        <label>
          {r
            ? 'Revision label'
            : s || f.kind === 'note' || f.kind === 'link'
              ? 'Title'
              : 'Project name'}
          <input
            className="field"
            autoFocus
            required
            maxLength={120}
            value={title}
            onChange={(e) => set(e.target.value)}
            placeholder={r ? 'Rev C · prototype' : 'Sensor board'}
          />
        </label>
        {f.kind === 'new' && (
          <p>Add requirements, revision folders and references after creating this project.</p>
        )}
        {r && (
          <p className="break-all">
            {r.path} {r.single}
          </p>
        )}
        {f.kind === 'link' && (
          <>
            <label>
              URL
              <input
                type="url"
                required
                className="field"
                value={link}
                onChange={(e) => url(e.target.value)}
              />
            </label>
            <p>
              Studio saves the URL locally. Paste relevant text below so the assistant can use the
              content offline.
            </p>
          </>
        )}
        {!r && f.kind !== 'new' && (
          <label>
            {f.kind === 'brief'
              ? 'Requirements for every message'
              : f.kind === 'link'
                ? 'Reference excerpt'
                : 'Decision, constraint or note'}
            <textarea
              className="field"
              rows={7}
              required={f.kind === 'note'}
              value={body}
              onChange={(e) => write(e.target.value)}
            />
          </label>
        )}
        {w.error && (
          <p role="alert" className="text-danger">
            {w.error}
          </p>
        )}
        <footer>
          {(s || r || f.kind === 'brief') && (
            <button
              type="button"
              disabled={!!w.working}
              className="text-danger mr-auto"
              onClick={async () => {
                const ok = r
                  ? await w.change({ op: 'remove_root', id: r.id })
                  : s
                    ? await w.change({ op: 'remove_note', id: s.id })
                    : await w.remove()
                if (ok) {
                  if (f.kind === 'brief') reset()
                  close()
                }
              }}
            >
              <Trash2 />
              {r ? 'Remove import' : 'Delete'}
            </button>
          )}
          <button type="button" className="secondary" onClick={close}>
            Cancel
          </button>
          <button className="primary" disabled={!!w.working || !title.trim()}>
            {f.kind === 'new' ? 'Create project' : 'Save'}
          </button>
        </footer>
      </form>
    </Dialog>
  )
}
