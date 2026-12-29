import { ChevronRight, RotateCcw } from 'lucide-react'
import { memo, useEffect, useId, useState } from 'react'
import type { Message } from '../lib/conversations'
import { CopyButton } from './CopyButton'
import { CoreMark } from './CoreMark'
import { IconButton } from './IconButton'
import { Markdown } from './Markdown'
import { ToolRunRow } from './ToolRunRow'

function useElapsedSeconds(running: boolean) {
  const [seconds, setSeconds] = useState(0)
  useEffect(() => {
    if (!running) return
    const startedAt = Date.now()
    const timer = window.setInterval(
      () => setSeconds(Math.floor((Date.now() - startedAt) / 1000)),
      1000,
    )
    return () => window.clearInterval(timer)
  }, [running])
  return seconds
}

function Thinking({ message }: { message: Message }) {
  const [open, setOpen] = useState(false)
  const id = useId()
  const waiting = message.runs?.some((run) => run.status === 'pending')
  const working =
    message.status === 'streaming' && !message.content && !waiting
  const elapsed = useElapsedSeconds(working)

  if (!working && !message.thinking) return null
  const label = working
    ? `Thinking${elapsed > 0 ? ` for ${elapsed}s` : ''}`
    : message.thinkingMs
      ? `Thought for ${Math.max(1, Math.round(message.thinkingMs / 1000))}s`
      : 'Thoughts'

  return (
    <div className="mb-3 text-sm text-muted">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={id}
        disabled={!message.thinking}
        onClick={() => setOpen(!open)}
        className="-ml-1 flex items-center gap-2.5 rounded-md px-1 py-0.5 tabular-nums transition-colors enabled:hover:text-ink"
      >
        <CoreMark size={working ? 20 : 15} active={working} />
        {label}
        {message.thinking && (
          <ChevronRight
            size={14}
            aria-hidden="true"
            className={`transition-transform ${open ? 'rotate-90' : ''}`}
          />
        )}
      </button>
      <div id={id} hidden={!open}>
        <p className="mt-2 border-l border-line pl-4 leading-relaxed whitespace-pre-wrap text-muted">
          {message.thinking?.trim()}
        </p>
      </div>
    </div>
  )
}

interface Props {
  message: Message
  /** Present only where a new reply can be requested. */
  onRetry?: () => void
}

export const ChatMessage = memo(function ChatMessage({
  message,
  onRetry,
}: Props) {
  if (message.role === 'user') {
    return (
      <div className="flex justify-end">
        <h2 className="sr-only">You</h2>
        <p className="max-w-[85%] rounded-2xl rounded-br-md border border-line bg-raised px-4 py-2.5 leading-relaxed wrap-anywhere whitespace-pre-wrap">
          {message.content}
        </p>
      </div>
    )
  }

  const { status, stats } = message
  return (
    <div>
      <h2 className="sr-only">JARVIS</h2>
      <Thinking message={message} />
      {message.runs && (
        <ul aria-label="Actions" className="mb-3 flex flex-col gap-1.5">
          {message.runs.map((run) => (
            <ToolRunRow key={run.id} run={run} />
          ))}
        </ul>
      )}
      {message.content && <Markdown text={message.content} />}
      {status === 'error' && (
        <p role="alert" className="mt-3 text-sm text-danger">
          {message.error}
        </p>
      )}
      {status === 'stopped' && (
        <p className="mt-3 text-sm text-muted">This reply was stopped.</p>
      )}
      {message.cutOff && (
        <p className="mt-3 text-sm text-warn">
          This reply reached the length limit and was cut off.
        </p>
      )}
      {status !== 'streaming' && (
        <div className="mt-2 -ml-2 flex items-center gap-0.5">
          {message.content && (
            <CopyButton label="Copy reply" getText={() => message.content} />
          )}
          {onRetry && (
            <IconButton
              icon={RotateCcw}
              label="Try again"
              onClick={onRetry}
              className="size-8!"
            />
          )}
          {stats && (
            <span className="ml-2 text-xs text-faint tabular-nums">
              {stats.tokens} tokens, {Math.round(stats.tokensPerSecond)}/s
            </span>
          )}
        </div>
      )}
    </div>
  )
})
