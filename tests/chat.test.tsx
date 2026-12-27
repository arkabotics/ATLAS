// @vitest-environment jsdom
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { beforeEach, afterEach, it, expect, vi } from 'vitest'
import { studio } from '../src/services/studio'
import type { Model, Turn, Update } from '../src/types/studio'
import App from '../src/App'

// This fixture lives only at the IPC boundary of the DOM tests.
const first: Model = {
  name: 'alpha',
  size: 1200,
  loaded: false,
  blocked: null,
  capabilities: ['completion'],
  details: {},
}
const catalog = {
  version: 'test',
  models: [first, { ...first, name: 'beta' }, { ...first, name: 'remote', blocked: 'Cloud model' }],
}
let root: Root
const control = (selector: string) => document.querySelector<HTMLButtonElement>(selector)!
async function click(selector: string) {
  await act(async () => control(selector).click())
}
const message = () => document.querySelector<HTMLTextAreaElement>('textarea')!
const send = 'button[aria-label="Send message"]'
const pick = 'button[aria-label="Select model"]'
async function render() {
  await act(async () => root.render(<App />))
}
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true)
  document.body.innerHTML = '<div id="root"></div>'
  root = createRoot(document.querySelector('#root')!)
  vi.spyOn(studio, 'catalog').mockResolvedValue(catalog)
  vi.spyOn(studio, 'list').mockResolvedValue([])
  vi.spyOn(studio, 'preferences').mockResolvedValue({
    theme: 'dark',
    context: 4096,
    keep_alive: 5,
    temperature: 0.4,
    default_model: '',
  })
})
afterEach(async () => {
  await act(async () => root.unmount())
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})
it('selects only local models and stops a streaming reply with the correct request ID', async () => {
  let finish!: () => void
  let emit!: (update: Update) => void
  const generate = vi.spyOn(studio, 'generate').mockImplementation((_, update) => {
    emit = update
    return new Promise<void>((resolve) => {
      finish = resolve
    })
  })
  const stop = vi.spyOn(studio, 'cancel').mockImplementation(async () => {
    finish()
    return true
  })
  const stored: Turn = {
    id: 1,
    question: 'Write a Python script',
    answer: 'partial reply',
    created: 1,
    model: 'beta',
    status: 'cancelled',
    error: null,
    metrics: null,
  }
  vi.spyOn(studio, 'turns').mockResolvedValue([stored])
  await render()
  await click(pick)
  expect(document.querySelector('.picker')?.textContent).not.toContain('remote')
  await click('.picker button:nth-of-type(2)')
  expect(control(pick).textContent).toContain('beta')
  await click('.suggestions button')
  expect(message().value).toContain('Python')
  await click(send)
  const request = generate.mock.calls[0]![0]
  expect(request.model).toBe('beta')
  expect(request.conversation).toHaveLength(36)
  await act(async () => {
    emit({ kind: 'started', value: 1 })
    emit({ kind: 'text', value: 'partial ' })
    emit({ kind: 'text', value: 'reply' })
    await import('../src/features/chat/Transcript')
  })
  expect(document.body.textContent).toContain('partial reply')
  expect(document.body.textContent).toContain('1 older turn omitted')
  await click('button[aria-label="Stop generation"]')
  expect(stop).toHaveBeenCalledWith(request.request_id)
  expect(document.body.textContent).toContain('Generation stopped')
  expect(message().disabled).toBe(false)
  await click(pick)
  await click('.picker button')
  expect(control(pick).textContent).toContain('alpha')
  expect(document.querySelector('.response-title')?.textContent).toContain('beta')
})
it('keeps drafts when offline and enables sending after refresh', async () => {
  vi.mocked(studio.catalog).mockRejectedValueOnce('Ollama is offline')
  await render()
  await click('.suggestions button')
  const draft = message().value
  expect(document.querySelector('[role=alert]')?.textContent).toContain('offline')
  expect(control(send).disabled).toBe(true)
  await click('.warning button')
  expect(message().value).toBe(draft)
  expect(control(send).disabled).toBe(false)
})
it('persists light mode through the settings service', async () => {
  const save = vi.spyOn(studio, 'save').mockResolvedValue()
  await render()
  await click('button[aria-label="Toggle theme"]')
  expect(save).toHaveBeenCalledWith(expect.objectContaining({ theme: 'light' }))
  expect(document.querySelector('.studio')?.getAttribute('data-theme')).toBe('light')
})

function mockProjects() {
  const project = { id: 12, name: 'Power board' }
  vi.spyOn(studio, 'projectList').mockResolvedValue([project])
  vi.spyOn(studio, 'projectChange').mockResolvedValue({
    ...project,
    brief: 'Use a 3.3 V rail',
    notice: '',
    roots: [{ id: 3, label: 'Rev D', single: null, path: 'board', archived: false }],
    sources: [
      {
        id: 5,
        root: 3,
        path: 'board.kicad_pcb',
        kind: 'text',
        pinned: false,
        archived: false,
        body: '',
        link: '',
        git: null,
      },
    ],
  })
  vi.spyOn(studio, 'turns').mockResolvedValue([])
  return vi.spyOn(studio, 'generate').mockResolvedValue()
}

it('separates hiding the panel from switching to Chat and restores the original draft', async () => {
  const generate = mockProjects()
  await render()
  expect(control('.chat-toggle').getAttribute('aria-pressed')).toBe('true')
  await click('.suggestions button')
  const draft = message().value
  await click('.project-toggle')
  expect(document.querySelector('.projects .project-list')).toBeTruthy()
  expect(control('.project-toggle').getAttribute('aria-pressed')).toBe('true')
  await click('.project-row')
  expect(document.querySelector('.brief')?.textContent).toContain('3.3 V')
  await click('[title="Attach most relevant excerpt to next message"]')
  await click('[title="Hide sidebar and stay in project"]')
  expect(document.querySelector('.projects')).toBeNull()
  expect(control('.active-project').textContent).toContain('Power board')
  await click('.project-prompts button')
  await click(send)
  expect(generate.mock.calls[0]![0]).toMatchObject({ project: 12, picks: [{ id: 5, chunk: null }] })
  expect(document.querySelector('.attachments')).toBeNull()
  await click('.chat-toggle')
  expect(document.querySelector('.active-project')).toBeNull()
  expect(message().value).toBe(draft)
  await click(send)
  expect(generate.mock.calls[1]![0]).toMatchObject({ project: null, picks: [] })
  expect(generate.mock.calls[1]![0].conversation).not.toBe(generate.mock.calls[0]![0].conversation)
})

it('keeps normal history on the left and project history on the right', async () => {
  const generate = mockProjects()
  const normal = { id: 'normal-chat', title: 'Lunch plans', model: 'alpha', updated: 2 }
  const board = { ...normal, id: 'board-chat', title: 'Voltage limits' }
  vi.mocked(studio.list).mockImplementation(async (_, __, scope) =>
    scope === 12 ? [board] : [normal],
  )
  await render()
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 5))
  })
  await click('aside .open-chat')
  await click('.project-toggle')
  await click('.project-row')
  await click('.project-tabs button:last-child')
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 5))
  })
  expect(control('aside .open-chat').textContent).toBe(normal.title)
  expect(control('.projects .open-chat').textContent).toBe(board.title)
  await click('.projects .open-chat')
  await click('.project-prompts button')
  const draft = message().value
  await click('aside .open-chat')
  expect(document.querySelector('.projects')).toBeNull()
  expect(message().value).toBe('')
  await click('.suggestions button')
  await click(send)
  expect(generate.mock.calls[0]![0]).toMatchObject({
    project: null,
    conversation: normal.id,
    picks: [],
  })
  await click('.project-toggle')
  await click('.project-row')
  expect(message().value).toBe(draft)
  await click(send)
  expect(generate.mock.calls[1]![0]).toMatchObject({ project: 12, conversation: board.id })
})

it('exits via the X, clears attachments and opens the library again on Project', async () => {
  const generate = mockProjects()
  await render()
  await click('.project-toggle')
  await click('.project-row')
  await click('[title="Attach most relevant excerpt to next message"]')
  await click('[title="Close project and return to Chat"]')
  expect(document.querySelector('.attachments')).toBeNull()
  expect(control('.chat-toggle').getAttribute('aria-pressed')).toBe('true')
  await click('.project-toggle')
  expect(document.querySelector('.projects .project-list')).toBeTruthy()
  await click('.chat-toggle')
  await click('.suggestions button')
  await click(send)
  expect(generate.mock.calls[0]![0]).toMatchObject({ project: null, picks: [] })
})
