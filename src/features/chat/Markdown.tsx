import { memo, useRef, useState, type ReactNode } from 'react'
import ReactMarkdown from 'react-markdown'
import gfm from 'remark-gfm'
import highlight from 'rehype-highlight'
import { Check, Copy } from 'lucide-react'
export function CopyButton({
  getText,
  caption = false,
}: {
  getText: () => string
  caption?: boolean
}) {
  const [result, setResult] = useState('')
  return (
    <button
      className="copy"
      title="Copy to clipboard"
      aria-label="Copy to clipboard"
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(getText())
          setResult('Copied')
        } catch {
          setResult('Copy failed')
        }
        setTimeout(() => setResult(''), 1800)
      }}
    >
      {result === 'Copied' ? <Check /> : <Copy />}
      {(caption || result) && <small>{result || 'Copy'}</small>}
    </button>
  )
}
function CodeBlock({ children }: { children?: ReactNode }) {
  const pre = useRef<HTMLPreElement>(null)
  return (
    <section className="code">
      <div className="flex items-center justify-between">
        <span>Code</span>
        <CopyButton getText={() => pre.current?.textContent ?? ''} caption />
      </div>
      <pre ref={pre}>{children}</pre>
    </section>
  )
}
export const Markdown = memo(function Markdown({ text }: { text: string }) {
  return (
    <div className="markdown">
      <ReactMarkdown
        skipHtml
        remarkPlugins={[gfm]}
        rehypePlugins={[[highlight, { detect: false }]]}
        components={{
          pre: CodeBlock,
          img: ({ alt }) => <span>{alt || '[Image omitted]'}</span>,
          a: ({ children }) => <span className="reference">{children}</span>,
          table: ({ children }) => (
            <div className="overflow-x-auto">
              <table>{children}</table>
            </div>
          ),
        }}
      >
        {text}
      </ReactMarkdown>
    </div>
  )
})
