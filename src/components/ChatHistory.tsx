import { useEffect, useRef, useState, type RefObject } from 'react'
import { Ellipsis, History, MessageSquare, Search, SquarePen, Trash2, X } from 'lucide-react'
import { studio, errorText } from '../services/studio'
import type { Conversation } from '../types/studio'
import type { Chat } from '../features/chat/useChat'
import { Dialog } from './Dialog'

export function ChatHistory({
  chat: c,
  project,
  searchRef,
  collapsed,
  toggle,
}: {
  chat: Chat
  project?: number
  searchRef?: RefObject<HTMLInputElement | null>
  collapsed?: boolean
  toggle?: () => void
}) {
  const [editing, setEditing] = useState<Conversation>()
  const [title, setTitle] = useState('')
  const [deleting, setDeleting] = useState(false)

  const [search, setSearch] = useState('')
  const [history, setHistory] = useState<Conversation[]>([])
  const [moreChats, setMoreChats] = useState(false)
  const request = useRef(0)
  const { revision, setIssue } = c
  const disabled = c.busy || !!c.workspace.working
  useEffect(() => {
    const token = ++request.current
    const timer = setTimeout(
      () => {
        void studio
          .list(search, 0, project)
          .then((data) => {
            if (token !== request.current) return
            setHistory(data)
            setMoreChats(data.length === 50)
          })
          .catch((e) => {
            if (token === request.current) setIssue(errorText(e))
          })
      },
      search ? 180 : 0,
    )
    return () => {
      clearTimeout(timer)
      request.current = token + 1
    }
  }, [search, project, revision, setIssue])
  async function more() {
    const token = request.current
    try {
      const next = await studio.list(search, history.length, project)
      if (token !== request.current) return
      setHistory([...history, ...next])
      setMoreChats(next.length === 50)
    } catch (e) {
      if (token === request.current) setIssue(errorText(e))
    }
  }
  return (
    <>
      {collapsed ? (
        <button
          className="nav"
          title="Search chats"
          onClick={() => {
            toggle?.()
            requestAnimationFrame(() => searchRef?.current?.focus())
          }}
        >
          <Search />
        </button>
      ) : (
        <label className="search">
          <Search />
          <input
            ref={searchRef}
            type="text"
            placeholder={project ? 'Search project chats' : 'Search chats'}
            value={search}
            maxLength={120}
            onChange={(e) => setSearch(e.target.value)}
          />
          {search ? (
            <button aria-label="Clear search" onClick={() => setSearch('')}>
              <X />
            </button>
          ) : (
            !project && <kbd>Ctrl K</kbd>
          )}
        </label>
      )}
      <div className="recents">
        <h3>{search ? 'Search results' : project ? 'Project chats' : 'Recent chats'}</h3>
        {history.map((item) => (
          <div
            key={item.id}
            className={
              'history-row ' +
              (c.workspace.active?.id === project && c.thread === item.id ? 'chosen' : '')
            }
          >
            <button
              className="open-chat"
              disabled={disabled}
              title={item.title}
              onClick={() => void c.open(item, project)}
            >
              <MessageSquare />
              <span className="truncate">{item.title}</span>
            </button>
            <button
              className="more"
              disabled={disabled}
              aria-label={'Manage ' + item.title}
              onClick={() => {
                setEditing(item)
                setTitle(item.title)
                setDeleting(false)
              }}
            >
              <Ellipsis />
            </button>
          </div>
        ))}
        {moreChats && (
          <button className="subtle" onClick={() => void more()}>
            Show more
          </button>
        )}
        {history.length === 0 && (
          <div className="no-history">
            <History />
            <div>{search ? 'No matching chats' : 'No conversations yet'}</div>
          </div>
        )}
      </div>

      {editing && (
        <Dialog
          title={deleting ? 'Delete conversation?' : 'Manage chat'}
          close={() => setEditing(undefined)}
        >
          {deleting ? (
            <>
              <p>
                This removes “{editing.title}” and its messages from local history. This cannot be
                undone.
              </p>
              <footer>
                <button className="secondary" onClick={() => setDeleting(false)}>
                  Cancel
                </button>
                <button
                  className="danger"
                  onClick={() => {
                    void c.remove(editing)
                    setEditing(undefined)
                  }}
                >
                  Delete chat
                </button>
              </footer>
            </>
          ) : (
            <form
              onSubmit={(e) => {
                e.preventDefault()
                void c.rename(editing, title)
                setEditing(undefined)
              }}
            >
              <label>
                Chat title
                <input
                  className="field"
                  autoFocus
                  value={title}
                  maxLength={100}
                  onChange={(e) => setTitle(e.target.value)}
                />
              </label>
              <footer>
                <button
                  className="text-danger mr-auto"
                  type="button"
                  onClick={() => setDeleting(true)}
                >
                  <Trash2 />
                  Delete
                </button>
                <button className="primary" disabled={!title.trim()}>
                  <SquarePen />
                  Rename
                </button>
              </footer>
            </form>
          )}
        </Dialog>
      )}
    </>
  )
}
