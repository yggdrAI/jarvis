import { ApiError, type ImportPayload } from './api'

/**
 * The first version of JARVIS kept conversations in localStorage. This moves
 * them to the server, and can go once nobody has any left.
 */
const PREFIX = 'jarvis.conversation.'

interface OldMessage {
  id: string
  role: 'user' | 'assistant'
  content: string
  status?: string
  thinking?: string
  thinkingMs?: number
  error?: string
  cutOff?: boolean
  stats?: { tokens: number; tokensPerSecond: number }
}

const STATUSES = ['done', 'stopped', 'error'] as const

function parse(json: string | null): ImportPayload | null {
  try {
    const old = JSON.parse(json ?? '')
    const updatedAt = Math.round(old.updatedAt)
    return {
      id: old.id,
      title: old.title,
      created_at: updatedAt,
      updated_at: updatedAt,
      messages: old.messages.map((m: OldMessage) => ({
        id: m.id,
        role: m.role,
        created_at: updatedAt,
        content: m.content,
        // One that was still streaming will never finish.
        status: STATUSES.find((s) => s === m.status) ?? 'stopped',
        thinking: m.thinking,
        thinking_ms: m.thinkingMs === undefined ? null : Math.round(m.thinkingMs),
        error: m.error,
        cut_off: m.cutOff ?? false,
        output_tokens: m.stats?.tokens,
        tokens_per_second: m.stats?.tokensPerSecond,
      })),
    }
  } catch {
    return null
  }
}

/** The request may succeed later, unlike one the server refuses. */
const isTemporary = (error: unknown) =>
  !(error instanceof ApiError) ||
  error.code === 'api_unreachable' ||
  error.code === 'storage_failed'

/**
 * Sends each stored conversation to the server, removing it from the browser
 * only once the server has it. Safe to repeat or to run in two tabs. Returns
 * how many could not be moved. Those stay where they are.
 */
export async function moveToServer(
  storage: Storage,
  send: (payload: ImportPayload) => Promise<void>,
): Promise<number> {
  const keys = Array.from({ length: storage.length }, (_, i) => storage.key(i))
  let failed = 0
  for (const key of keys) {
    if (!key?.startsWith(PREFIX)) continue
    const payload = parse(storage.getItem(key))
    if (!payload) {
      failed += 1
      continue
    }
    try {
      await send(payload)
      storage.removeItem(key)
    } catch (error) {
      if (isTemporary(error)) throw error
      failed += 1
    }
  }
  return failed
}
