import {
  Ban,
  Check,
  CircleAlert,
  Clock,
  LoaderCircle,
  ShieldQuestionMark,
  type LucideIcon,
} from 'lucide-react'
import { useState } from 'react'
import { ApiError } from '../lib/api'
import { decideRun, type ToolRun } from '../lib/system'

const LOOK: Record<
  ToolRun['status'],
  { icon: LucideIcon; label: string; colour: string }
> = {
  pending: { icon: ShieldQuestionMark, label: 'Needs approval', colour: 'text-warn' },
  running: { icon: LoaderCircle, label: 'Running', colour: 'text-accent' },
  done: { icon: Check, label: 'Done', colour: 'text-ok' },
  failed: { icon: CircleAlert, label: 'Failed', colour: 'text-danger' },
  denied: { icon: Ban, label: 'Denied', colour: 'text-muted' },
  expired: { icon: Clock, label: 'Not approved in time', colour: 'text-muted' },
  cancelled: { icon: Ban, label: 'Cancelled', colour: 'text-muted' },
}

interface Props {
  run: ToolRun
  /** Shown at the end of the line. */
  time?: string
  onDecided?: (run: ToolRun) => void
}

export function ToolRunRow({ run, time, onDecided }: Props) {
  if (run.status === 'pending')
    return <Approval run={run} onDecided={onDecided} />
  const { icon: Icon, label, colour } = LOOK[run.status]
  return (
    <li className="flex items-start gap-2.5 text-sm">
      <Icon size={15} aria-hidden="true" className={`mt-0.5 shrink-0 ${colour}`} />
      <span className="min-w-0 flex-1 wrap-anywhere text-muted">
        {run.summary}
        {run.status === 'done' ? (
          <span className="sr-only">, done</span>
        ) : (
          <span className={colour}>
            {' '}
            {label}
            {run.error && `. ${run.error}`}
          </span>
        )}
      </span>
      {time && <span className="shrink-0 text-xs text-faint">{time}</span>}
    </li>
  )
}

function Approval({ run, onDecided }: Omit<Props, 'time'>) {
  const [deciding, setDeciding] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const decide = async (approve: boolean) => {
    setDeciding(true)
    setError(null)
    try {
      const decided = await decideRun(run.id, approve)
      onDecided?.(decided)
    } catch (error) {
      setError(
        error instanceof ApiError ? error.message : 'Something went wrong.',
      )
      setDeciding(false)
    }
  }

  return (
    <li
      aria-label={`Approve: ${run.summary}`}
      className="rounded-xl border border-warn/40 bg-raised px-4 py-3 text-sm"
    >
      <p className="flex items-start gap-2.5">
        <ShieldQuestionMark
          size={17}
          aria-hidden="true"
          className="mt-0.5 shrink-0 text-warn"
        />
        <span className="min-w-0 wrap-anywhere">
          <span className="font-medium">{run.summary}?</span>
          <span className="block text-muted">
            {run.origin === 'model' ? 'JARVIS wants to do this.' : 'You asked for this.'}
            {run.risk === 'destructive' && ' It may lose unsaved work or data.'}
          </span>
        </span>
      </p>
      {run.detail && (
        <p className="mt-2 max-h-32 overflow-y-auto pl-7 wrap-anywhere whitespace-pre-wrap text-muted">
          {run.detail}
        </p>
      )}
      {error && (
        <p role="alert" className="mt-2 pl-7 text-danger">
          {error}
        </p>
      )}
      <div className="mt-3 flex gap-2 pl-7">
        <button
          type="button"
          disabled={deciding}
          onClick={() => void decide(true)}
          className="rounded-lg bg-accent-fill px-3.5 py-1.5 font-medium text-white transition-colors hover:bg-accent-fill-hover disabled:opacity-60"
        >
          Approve
        </button>
        <button
          type="button"
          disabled={deciding}
          onClick={() => void decide(false)}
          className="rounded-lg border border-line px-3.5 py-1.5 text-muted transition-colors hover:bg-hover hover:text-ink disabled:opacity-60"
        >
          Deny
        </button>
      </div>
    </li>
  )
}
