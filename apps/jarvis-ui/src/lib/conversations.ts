import type { ToolRun } from './system'

export interface Message {
  id: string
  role: 'user' | 'assistant'
  content: string
  /** The model's reasoning. Shown on request, never used as history. */
  thinking?: string
  thinkingMs?: number
  /** What was done on this computer for the reply, oldest first. */
  runs?: ToolRun[]
  status: 'streaming' | 'done' | 'stopped' | 'error'
  error?: string
  /** The reply hit the length limit. */
  cutOff?: boolean
  /** The server has not confirmed that it stored this. */
  unsent?: boolean
  stats?: { tokens: number; tokensPerSecond: number }
}

export interface ConversationSummary {
  id: string
  title: string
  updatedAt: number
}

export interface Conversation extends ConversationSummary {
  /** Null until loaded from the server. */
  messages: Message[] | null
  /** The server has something newer. */
  stale?: boolean
  /** The server does not know about this conversation yet. */
  unsaved?: boolean
}

/** Matches the server's per-message limit, with room to spare. */
export const MAX_INPUT_CHARS = 32_000
const TITLE_CHARS = 60

export function titleFrom(text: string): string {
  const line = text.trim().replace(/\s+/g, ' ')
  const chars = [...line]
  return chars.length <= TITLE_CHARS
    ? line
    : `${chars.slice(0, TITLE_CHARS).join('').trimEnd()}…`
}

const isStreaming = (message: Message) => message.status === 'streaming'

/** Another tab is generating a reply here, or this one was until it reloaded. */
export const hasForeignReply = (
  conversation: Conversation,
  generatingId: string | null,
) =>
  conversation.id !== generatingId &&
  (conversation.messages?.some(isStreaming) ?? false)

/** Applies the server's list, keeping messages that are already loaded. */
export function mergeList(
  local: Conversation[],
  server: ConversationSummary[],
  generatingId: string | null,
): Conversation[] {
  const known = new Map(local.map((c) => [c.id, c]))
  const merged = server.map((summary): Conversation => {
    const mine = known.get(summary.id)
    known.delete(summary.id)
    if (!mine) return { ...summary, messages: null }
    if (mine.id === generatingId) return { ...mine, title: summary.title }
    return {
      ...mine,
      ...summary,
      unsaved: false,
      stale:
        mine.stale ||
        mine.updatedAt !== summary.updatedAt ||
        mine.messages?.some(isStreaming),
    }
  })
  // The rest were deleted elsewhere, unless the server never had them.
  const localOnly = [...known.values()].filter(
    (c) => c.unsaved || c.id === generatingId,
  )
  return [...merged, ...localOnly]
}

/** Applies the server's messages, keeping one that could not be sent. */
export function mergeLoaded(
  local: Conversation,
  server: Conversation,
): Conversation {
  const stored = new Set(server.messages?.map((m) => m.id))
  const mine = local.messages ?? []
  const from = mine.findIndex((m) => m.unsent && !stored.has(m.id))
  const unsent = from < 0 ? [] : mine.slice(from)
  return { ...server, messages: [...(server.messages ?? []), ...unsent] }
}

export interface Group {
  label: string
  conversations: ConversationSummary[]
}

export function groupByAge(
  conversations: ConversationSummary[],
  now = new Date(),
): Group[] {
  const midnight = (daysAgo: number) =>
    new Date(
      now.getFullYear(),
      now.getMonth(),
      now.getDate() - daysAgo,
    ).getTime()
  const bounds: [string, number][] = [
    ['Today', midnight(0)],
    ['Yesterday', midnight(1)],
    ['Last 7 days', midnight(7)],
    ['Older', -Infinity],
  ]
  const groups = bounds.map(([label]): Group => ({ label, conversations: [] }))
  for (const conversation of conversations.toSorted(
    (a, b) => b.updatedAt - a.updatedAt,
  )) {
    const index = bounds.findIndex(([, from]) => conversation.updatedAt >= from)
    groups[index].conversations.push(conversation)
  }
  return groups.filter((group) => group.conversations.length > 0)
}

/** "qwen3:4b" → "Qwen3 4B" */
export function modelLabel(model: string): string {
  const [name, tag] = model.split(':')
  const label = name.charAt(0).toUpperCase() + name.slice(1)
  if (!tag || tag === 'latest') return label
  return `${label} ${tag.replace(/^[\d.]+[bm]\b/, (size) => size.toUpperCase())}`
}
