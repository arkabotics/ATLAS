import { describe, it, expect } from 'vitest'
import { renderToStaticMarkup } from 'react-dom/server'
import { Markdown } from '../src/features/chat/Markdown'
import { presetName, selectModel } from '../src/features/models/selection'
import type { Model } from '../src/types/studio'
const model: Model = {
  name: 'local',
  blocked: null,
  size: 4000,
  details: {},
  loaded: false,
  capabilities: ['completion'],
}
const cloud = { ...model, name: 'alias', blocked: 'Cloud model' }
describe('model choice', () => {
  it('fails closed when only remote entries exist', () => {
    expect(selectModel([cloud], cloud.name, cloud.name)).toBeUndefined()
  })
  it('respects a local override, the saved default, then loaded models', () => {
    const loaded = { ...model, name: 'loaded', loaded: true }
    const list = [cloud, model, loaded]
    expect(selectModel(list, 'local', 'loaded')).toBe(model)
    expect(selectModel(list, 'missing', 'local')).toBe(model)
    expect(selectModel(list, 'alias', 'alias')).toBe(loaded)
  })
  it('distinguishes a custom context from a preset', () => {
    expect(
      presetName({
        context: 4096,
        keep_alive: 0,
        theme: 'dark',
        temperature: 0.2,
        default_model: '',
      }),
    ).toBe('Custom')
  })
})
describe('assistant content', () => {
  const render = (text: string) => renderToStaticMarkup(<Markdown text={text} />)
  it('renders headings, emphasis, GFM tables and highlighted code', () => {
    const html = render(
      '# Circuit\n\n**Outputs**\n\n|a|b|\n|-|-|\n|0|1|\n\n```python\ndef invert(a):\n  return not a\n```',
    )
    for (const fragment of [
      '<h1>Circuit</h1>',
      '<strong>Outputs</strong>',
      '<table>',
      'hljs-keyword',
      'Copy to clipboard',
    ])
      expect(html).toContain(fragment)
  })
  it('does not inject active HTML, links or image requests', () => {
    const html = render(
      '![image](https://example.org/a.png) [link](https://example.org)\n\n<script>alert(1)</script>',
    )
    expect(html).not.toMatch(/<img|href=|<script|https?:/)
  })
})
