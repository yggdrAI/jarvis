import type { Connection } from '../hooks/useConnection'

const LOOK: Record<Connection['state'], { label: string; dot: string }> = {
  connecting: { label: 'Connecting', dot: 'bg-faint' },
  online: { label: 'Online', dot: 'bg-ok' },
  degraded: { label: 'Model unavailable', dot: 'bg-warn' },
  unpaired: { label: 'Not paired', dot: 'bg-warn' },
  offline: { label: 'Offline', dot: 'bg-danger' },
}

export function ConnectionBadge({ state }: Pick<Connection, 'state'>) {
  const { label, dot } = LOOK[state]
  return (
    <p
      role="status"
      className="flex shrink-0 items-center gap-2 px-2 text-sm text-muted"
    >
      <span aria-hidden="true" className={`size-2 rounded-full ${dot}`} />
      {label}
    </p>
  )
}
