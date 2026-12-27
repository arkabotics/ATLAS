import { memo } from 'react'
import { ArrowUpRight, Bug, CodeXml, Cpu } from 'lucide-react'

// A family of cubic curves forms an interference pattern. No animation loop or canvas.
export const Wave = memo(function Wave() {
  return (
    <svg viewBox="0 0 760 150" className="wave" aria-hidden="true">
      <defs>
        <linearGradient id="spectrum">
          <stop stopColor="#6a75ff" stopOpacity="0" />
          <stop offset=".22" stopColor="#6d86ff" />
          <stop offset=".44" stopColor="#af9bff" />
          <stop offset=".58" stopColor="#c6a4ff" />
          <stop offset=".78" stopColor="#9350fa" />
          <stop offset="1" stopColor="#a260ff" stopOpacity="0" />
        </linearGradient>
        <pattern id="dots" width="14" height="14" patternUnits="userSpaceOnUse">
          <circle cx="7" cy="7" r=".85" fill="currentColor" />
        </pattern>
      </defs>
      <rect width="760" height="150" fill="url(#dots)" opacity=".22" />
      <g fill="none" stroke="url(#spectrum)">
        {Array.from({ length: 46 }, (_, i) => {
          const a = i / 45
          return (
            <path
              key={i}
              opacity={0.36 + 0.38 * Math.cos(a * Math.PI) ** 2}
              strokeWidth={i % 6 === 0 ? 1.05 : 0.68}
              d={`M0 80 C 140 ${60 + a * 78} 168 ${148 - 156 * a} 286 ${65 + a * 36} S 422 ${-59 + a * 257} 522 ${73 - a * 15} S 656 ${65 + 90 * a} 760 63`}
            />
          )
        })}
        {Array.from({ length: 18 }, (_, i) => (
          <path
            key={i}
            opacity=".37"
            strokeWidth=".75"
            d={`M0 85 C190 ${115 - i * 5} 211 ${-33 + i * 2} 328 ${67 + i * 3} S492 ${140 - i * 9} 550 79 S670 48 760 88`}
          />
        ))}
      </g>
    </svg>
  )
})
const prompts = [
  {
    icon: CodeXml,
    title: 'Write code',
    detail: 'Generate a Python script',
    prompt:
      'Write a Python script that reads a sensor log from a CSV, filters noisy samples, and plots the result.',
  },
  {
    icon: Bug,
    title: 'Debug an issue',
    detail: 'Find the root cause',
    prompt:
      'Help me debug the following error. Explain the likely cause and suggest a minimal fix.\n\n',
  },
  {
    icon: Cpu,
    title: 'Explore hardware',
    detail: 'Design an RTL module',
    prompt:
      'Design a parameterized synchronous FIFO in SystemVerilog. Explain the boundary conditions and include a testbench.',
  },
]
export function Suggestions({ choose }: { choose: (text: string) => void }) {
  return (
    <div className="suggestions">
      {prompts.map(({ icon: Icon, title, detail, prompt }) => (
        <button key={title} onClick={() => choose(prompt)} title={prompt}>
          <div className="flex justify-between">
            <Icon />
            <ArrowUpRight />
          </div>
          <strong>{title}</strong>
          <small>{detail}</small>
        </button>
      ))}
    </div>
  )
}
