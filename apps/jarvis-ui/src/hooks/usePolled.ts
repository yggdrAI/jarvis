import { useEffect, useState } from 'react'
import { ApiError } from '../lib/api'

export interface Polled<T> {
  data?: T
  /** Why there is no current data. */
  error?: string
}

/**
 * Loads something now, whenever `revision` changes, and then again and again
 * while the page is visible. `load` must be stable.
 */
export function usePolled<T>(
  load: () => Promise<T>,
  intervalMs: number,
  revision: number,
): Polled<T> {
  const [state, setState] = useState<Polled<T>>({})

  useEffect(() => {
    let cancelled = false
    let timer: number | undefined

    const poll = async () => {
      window.clearTimeout(timer)
      let next: Polled<T>
      try {
        next = { data: await load() }
      } catch (error) {
        next = {
          error:
            error instanceof ApiError ? error.message : 'Something went wrong.',
        }
      }
      if (cancelled) return
      setState(next)
      window.clearTimeout(timer)
      if (!document.hidden) timer = window.setTimeout(poll, intervalMs)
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
  }, [load, intervalMs, revision])

  return state
}
