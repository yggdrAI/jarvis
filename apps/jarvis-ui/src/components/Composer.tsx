import { ArrowUp, Square } from 'lucide-react'
import {
  useLayoutEffect,
  type KeyboardEvent,
  type RefObject,
} from 'react'
import type { Connection } from '../hooks/useConnection'
import { MAX_INPUT_CHARS, modelLabel } from '../lib/conversations'

const MAX_HEIGHT_PX = 220

interface Props {
  inputRef: RefObject<HTMLTextAreaElement | null>
  draft: string
  onDraftChange: (draft: string) => void
  connection: Connection
  /** Where a reply is being generated, relative to this conversation. */
  generating: 'here' | 'other chat' | 'other tab' | null
  /** The conversation is not ready for a message. */
  disabled: boolean
  onSend: (text: string) => void
  onStop: () => void
}

function ModelIndicator({ connection }: { connection: Connection }) {
  const { status } = connection
  if (!status) return <span>Waiting for JARVIS core</span>
  const { model_status: model } = status
  const running =
    connection.state === 'online' && model?.loaded
      ? (model.gpu_percent ?? 0) >= 100
        ? 'On GPU'
        : model.gpu_percent
          ? `${model.gpu_percent}% on GPU`
          : 'On CPU'
      : null
  return (
    <span className="flex flex-wrap items-center gap-x-2">
      <span className="font-medium text-ink">{modelLabel(status.model)}</span>
      <span className={status.local ? 'text-accent' : 'text-warn'}>
        {status.local ? 'Local' : 'Remote'}
      </span>
      {running && <span className="text-faint">{running}</span>}
    </span>
  )
}

export function Composer({
  inputRef,
  draft,
  onDraftChange,
  connection,
  generating,
  disabled,
  onSend,
  onStop,
}: Props) {
  useLayoutEffect(() => {
    const input = inputRef.current
    if (!input) return
    input.style.height = 'auto'
    input.style.height = `${Math.min(input.scrollHeight, MAX_HEIGHT_PX)}px`
  }, [draft, inputRef])

  const excess = draft.length - MAX_INPUT_CHARS
  const canSend = draft.trim() !== '' && excess <= 0 && !generating && !disabled

  const submit = () => {
    if (!canSend) return
    onSend(draft.trim())
    onDraftChange('')
  }

  const onKeyDown = (event: KeyboardEvent) => {
    // Enter while composing accepts an input method suggestion.
    if (
      event.key !== 'Enter' ||
      event.shiftKey ||
      event.nativeEvent.isComposing
    )
      return
    event.preventDefault()
    submit()
  }

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault()
        submit()
      }}
      className="composer rounded-2xl border border-line transition-colors focus-within:border-accent/50"
    >
      <textarea
        ref={inputRef}
        value={draft}
        onChange={(event) => onDraftChange(event.target.value)}
        onKeyDown={onKeyDown}
        rows={1}
        aria-label="Message JARVIS"
        placeholder="Message JARVIS"
        className="block w-full resize-none bg-transparent px-4 pt-3.5 pb-1 leading-relaxed outline-none placeholder:text-faint"
      />
      <div className="flex items-center justify-between gap-3 py-2 pr-2 pl-4 text-xs text-muted">
        {excess > 0 ? (
          <span role="alert" className="text-danger">
            {excess.toLocaleString()} characters over the limit
          </span>
        ) : generating === 'other chat' ? (
          <span>JARVIS is replying in another conversation</span>
        ) : generating === 'other tab' ? (
          <span>JARVIS is replying in another tab</span>
        ) : (
          <ModelIndicator connection={connection} />
        )}
        {generating === 'here' ? (
          <button
            type="button"
            onClick={onStop}
            aria-label="Stop reply"
            title="Stop reply"
            className="grid size-9 shrink-0 place-items-center rounded-xl border border-line bg-raised text-ink transition-colors hover:border-accent"
          >
            <Square size={13} fill="currentColor" aria-hidden="true" />
          </button>
        ) : (
          <button
            type="submit"
            disabled={!canSend}
            aria-label="Send message"
            title="Send message"
            className="grid size-9 shrink-0 place-items-center rounded-xl bg-accent-fill text-white transition-colors hover:bg-accent-fill-hover disabled:bg-hover disabled:text-faint"
          >
            <ArrowUp size={18} aria-hidden="true" />
          </button>
        )}
      </div>
    </form>
  )
}
