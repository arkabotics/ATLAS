import { useEffect, useRef, useState } from 'react'
import { editor } from 'monaco-editor/editor'
import EditorWorker from 'monaco-editor/editor/editor.worker.js?worker'
import 'monaco-editor/languages/definitions/python/register.js'
import 'monaco-editor/languages/definitions/cpp/register.js'
import 'monaco-editor/languages/definitions/typescript/register.js'
import 'monaco-editor/languages/definitions/javascript/register.js'
import 'monaco-editor/languages/definitions/rust/register.js'
import 'monaco-editor/languages/definitions/systemverilog/register.js'
import 'monaco-editor/languages/definitions/markdown/register.js'
import 'monaco-editor/editor/contrib/find/browser/findController.js'
import { Dialog } from '../../components/Dialog'
import type { Workspace } from '../projects/useProject'
import type { FileView, Source } from '../../types/project'

Object.assign(self, { MonacoEnvironment: { getWorker: () => new EditorWorker() } })
const modes: Record<string, string> = {
  py: 'python',
  c: 'cpp',
  cpp: 'cpp',
  cc: 'cpp',
  h: 'cpp',
  rs: 'rust',
  ts: 'typescript',
  tsx: 'typescript',
  js: 'javascript',
  jsx: 'javascript',
  sv: 'systemverilog',
  v: 'systemverilog',
  md: 'markdown',
}
export default function Editor({
  w,
  doc,
  theme,
}: {
  w: Workspace
  doc: { source: Source; view: FileView }
  theme: string
}) {
  const { source: s, view: v } = doc
  const host = useRef<HTMLDivElement>(null)
  const [buffer, setBuffer] = useState(v.text)
  const [review, diff] = useState(false)
  const [discard, ask] = useState(false)
  const readOnly =
    s.kind !== 'text' || s.archived || w.active?.roots.some((r) => r.id === s.root && r.archived)
  const dirty = buffer !== v.text
  const latest = useRef(buffer)
  latest.current = buffer
  function close() {
    w.report('')
    w.setEditing(undefined)
  }
  useEffect(() => {
    const mode = modes[s.path.split('.').at(-1)?.toLowerCase() ?? ''] ?? 'plaintext'
    const options = {
      automaticLayout: true,
      minimap: { enabled: false },
      theme: theme === 'dark' ? 'vs-dark' : 'vs',
      fontSize: 14,
      scrollBeyondLastLine: false,
      links: false,
      stickyScroll: { enabled: false },
      wordWrap: readOnly ? ('on' as const) : ('off' as const),
    }
    if (review) {
      const original = editor.createModel(v.text, mode)
      const modified = editor.createModel(latest.current, mode)
      const diffEditor = editor.createDiffEditor(host.current!, {
        ...options,
        readOnly: true,
        renderSideBySide: true,
      })
      diffEditor.setModel({ original, modified })
      return () => {
        diffEditor.dispose()
        original.dispose()
        modified.dispose()
      }
    }
    const ed = editor.create(host.current!, {
      ...options,
      language: mode,
      value: latest.current,
      readOnly,
    })
    const sub = ed.onDidChangeModelContent(() => {
      setBuffer(ed.getModel()!.getValue(undefined, true))
      ask(false)
    })
    return () => {
      sub.dispose()
      ed.dispose()
    }
  }, [readOnly, review, s.path, theme, v.text])
  return (
    <Dialog
      wide
      title={(review ? 'Review changes · ' : '') + s.path}
      close={() => {
        if (!w.working) {
          if (dirty) ask(true)
          else close()
        }
      }}
    >
      <div className="monaco-host" ref={host} />
      {w.error && (
        <p role="alert" className="text-danger">
          {w.error}
        </p>
      )}
      <footer>
        {discard ? (
          <>
            <p>Discard unsaved edits?</p>
            <button className="secondary" onClick={() => ask(false)}>
              Keep editing
            </button>
            <button className="danger" onClick={close}>
              Discard
            </button>
          </>
        ) : (
          <>
            {!readOnly && !review && !dirty && v.previous !== null && (
              <button
                className="secondary"
                onClick={() => {
                  setBuffer(v.previous!)
                  diff(true)
                }}
              >
                Review rollback
              </button>
            )}
            {readOnly && <span className="mr-auto">Read-only · indexed source</span>}
            {!dirty && (
              <button
                className="secondary"
                onClick={() => {
                  w.attach(s.id, s.path)
                  close()
                }}
              >
                Attach excerpt
              </button>
            )}
            {review ? (
              <>
                <button className="secondary" disabled={!!w.working} onClick={() => diff(false)}>
                  Back to editor
                </button>
                <button
                  className="primary"
                  disabled={!!w.working}
                  onClick={async () => {
                    if (await w.change({ op: 'save', id: s.id, version: v.version, body: buffer }))
                      close()
                  }}
                >
                  Approve &amp; save
                </button>
              </>
            ) : (
              !readOnly && (
                <button className="primary" disabled={!dirty} onClick={() => diff(true)}>
                  Review changes
                </button>
              )
            )}
          </>
        )}
      </footer>
    </Dialog>
  )
}
