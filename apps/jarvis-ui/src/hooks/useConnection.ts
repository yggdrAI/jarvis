import { useCallback, useEffect, useState } from 'react'
import { ApiError, fetchStatus, type Status } from '../lib/api'

const POLL_MS = 5000
const TIMEOUT_MS = 8000

export interface Connection {
  /** Unpaired means that the API is up but does not know this browser. */
  state: 'connecting' | 'online' | 'degraded' | 'offline' | 'unpaired'
  /** What is wrong and how to fix it. */
  problem?: string
  /** Last known status, kept while offline. */
  status?: Status
}

function describe(status: Status): Connection {
  if (status.error)
    return { state: 'degraded', problem: status.error.message, status }
  if (!status.model_status?.available)
    return {
      state: 'degraded',
      problem: `The model ${status.model} isn't installed. Run: ollama pull ${status.model}`,
      status,
    }
  return { state: 'online', status }
}

/** What a failed status check says about the connection. */
function failure(error: unknown, previous: Connection): Connection {
  const code = error instanceof ApiError ? error.code : 'api_unreachable'
  if (code === 'unauthorized') return { state: 'unpaired' }
  return {
    state: 'offline',
    problem:
      error instanceof ApiError && code !== 'api_unreachable'
        ? error.message
        : "JARVIS core isn't responding. Start it with: cargo run -p jarvis-api",
    status: previous.status,
  }
}

export function useConnection() {
  const [connection, setConnection] = useState<Connection>({
    state: 'connecting',
  })
  const [checks, setChecks] = useState(0)
  const checkNow = useCallback(() => setChecks((n) => n + 1), [])

  useEffect(() => {
    let cancelled = false
    let timer: number | undefined

    const poll = async () => {
      window.clearTimeout(timer)
      try {
        const status = await fetchStatus(AbortSignal.timeout(TIMEOUT_MS))
        if (!cancelled) setConnection(describe(status))
      } catch (error) {
        if (!cancelled) setConnection((previous) => failure(error, previous))
      }
      if (cancelled) return
      window.clearTimeout(timer)
      if (!document.hidden) timer = window.setTimeout(poll, POLL_MS)
    }
    const onVisible = () => {
      if (!document.hidden) void poll()
    }

    void poll()
    document.addEventListener('visibilitychange', onVisible)
    return () => {
      cancelled = true
      window.clearTimeout(timer)
      document.removeEventListener('visibilitychange', onVisible)
    }
  }, [checks])

  return { connection, checkNow }
}
