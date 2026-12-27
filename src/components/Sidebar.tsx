import type { RefObject } from 'react'
import { Box, PanelLeft, Plus, Settings2 } from 'lucide-react'
import type { Chat } from '../features/chat/useChat'
import { ChatHistory } from './ChatHistory'
import mark from '../mark.svg'
export type Panel = 'models' | 'settings' | null
export function Sidebar({
  chat: c,
  show,
  collapsed,
  toggle,
  searchRef,
  start,
}: {
  chat: Chat
  show: (p: Panel) => void
  collapsed: boolean
  toggle: () => void
  searchRef: RefObject<HTMLInputElement | null>
  start: () => void
}) {
  return (
    <aside className={collapsed ? 'collapsed' : ''}>
      <div className="brand flex items-center">
        <img src={mark} width="33" height="33" alt="" />
        <div>
          Arkabotics <span>AI Studio</span>
        </div>
      </div>
      <button
        className="start primary"
        onClick={start}
        disabled={c.busy || !!c.workspace.working}
        title="New chat (Ctrl+N)"
      >
        <Plus />
        <span>New chat</span>
        <kbd>Ctrl N</kbd>
      </button>
      <ChatHistory chat={c} collapsed={collapsed} toggle={toggle} searchRef={searchRef} />
      <div className="mt-auto">
        <button className="nav" title="Model manager" onClick={() => show('models')}>
          <Box />
          <span>Model manager</span>
        </button>
        <button className="nav" title="Settings" onClick={() => show('settings')}>
          <Settings2 />
          <span>Settings</span>
        </button>
        <div className="side-footer">
          <button
            className="icon"
            aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            onClick={toggle}
          >
            <PanelLeft />
          </button>
          <span>v0.2.2</span>
        </div>
      </div>
    </aside>
  )
}
