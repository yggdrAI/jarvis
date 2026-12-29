import type { Conversation, ConversationSummary, Message } from './conversations'
import type { ToolRun } from './system'

export interface ApiErrorInfo {
  code: string
  message: string
}

export interface Status {
  provider: string
  model: string
  local: boolean
  model_status: {
    available: boolean
    loaded: boolean
    gpu_percent: number | null
  } | null
  error: ApiErrorInfo | null
}

interface WireConversation {
  id: string
  title: string
  created_at: number
  updated_at: number
}

interface WireMessage {
  id: string
  role: Message['role']
  created_at: number
  content: string
  status: Message['status']
  thinking?: string | null
  thinking_ms?: number | null
  error?: string | null
  cut_off?: boolean
  output_tokens?: number | null
  tokens_per_second?: number | null
}

export interface ImportPayload extends WireConversation {
  messages: WireMessage[]
}

interface LoadedConversation extends ImportPayload {
  tool_runs?: ToolRun[]
}

export type StreamEvent =
  | { type: 'thinking'; text: string }
  | { type: 'content'; text: string }
  /** Also sent again when the run gets further. */
  | { type: 'tool'; run: ToolRun }
  | {
      type: 'done'
      reason: 'stop' | 'length'
      output_tokens: number
      tokens_per_second: number
    }

export class ApiError extends Error {
  readonly code: string

  constructor({ code, message }: ApiErrorInfo) {
    super(message)
    this.code = code
  }
}

const unreachable = () =>
  new ApiError({
    code: 'api_unreachable',
    message: "JARVIS core isn't responding. Check that jarvis-api is running.",
  })

const interrupted = () =>
  new ApiError({
    code: 'interrupted',
    message: 'The connection dropped before the reply finished.',
  })

/** Network failures become ApiErrors. Aborts pass through untouched. */
export async function request(path: string, init?: RequestInit): Promise<Response> {
  let response: Response
  try {
    response = await fetch(path, init)
  } catch (error) {
    if (init?.signal?.aborted) throw error
    throw unreachable()
  }
  if (response.ok) return response
  const body = await response.json().catch(() => null)
  // Without our error shape, the answer came from the proxy, not the API.
  throw body?.error?.message ? new ApiError(body.error) : unreachable()
}

export async function fetchStatus(signal?: AbortSignal): Promise<Status> {
  return (await request('/api/status', { signal })).json()
}

export const json = (method: string, body: unknown): RequestInit => ({
  method,
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify(body),
})

const toSummary = (wire: WireConversation): ConversationSummary => ({
  id: wire.id,
  title: wire.title,
  updatedAt: wire.updated_at,
})

const toMessage = (wire: WireMessage): Message => ({
  id: wire.id,
  role: wire.role,
  content: wire.content,
  status: wire.status,
  thinking: wire.thinking ?? undefined,
  thinkingMs: wire.thinking_ms ?? undefined,
  error: wire.error ?? undefined,
  cutOff: wire.cut_off,
  stats:
    wire.output_tokens != null && wire.tokens_per_second != null
      ? { tokens: wire.output_tokens, tokensPerSecond: wire.tokens_per_second }
      : undefined,
})

/**
 * Trades a pairing code for access. The credential arrives in a cookie that
 * scripts cannot read, so there is nothing here to keep or to leak.
 */
export async function pairBrowser(code: string): Promise<void> {
  const name = `Browser on ${navigator.platform || 'this computer'}`
  await request(
    '/api/auth/pair',
    json('POST', { code, name: name.slice(0, 60), delivery: 'cookie' }),
  )
}

/** Ends this browser's access. */
export async function unpairBrowser(): Promise<void> {
  await request('/api/auth/unpair', { method: 'POST' })
}

const conversationPath = (id: string) =>
  `/api/conversations/${encodeURIComponent(id)}`

export async function listConversations(): Promise<ConversationSummary[]> {
  const response = await request('/api/conversations')
  const body: { conversations: WireConversation[] } = await response.json()
  return body.conversations.map(toSummary)
}

export async function getConversation(id: string): Promise<Conversation> {
  const response = await request(conversationPath(id))
  const body: LoadedConversation = await response.json()
  const messages = body.messages.map((wire) => {
    const runs = body.tool_runs?.filter((run) => run.message_id === wire.id)
    return { ...toMessage(wire), runs: runs?.length ? runs : undefined }
  })
  return { ...toSummary(body), messages }
}

/** Safe to repeat with the same ID. */
export async function createConversation(
  id: string,
  title: string,
  signal: AbortSignal,
): Promise<void> {
  await request('/api/conversations', {
    ...json('POST', { id, title }),
    signal,
  })
}

export async function renameConversation(
  id: string,
  title: string,
): Promise<ConversationSummary> {
  const response = await request(conversationPath(id), json('PATCH', { title }))
  return toSummary(await response.json())
}

export async function deleteConversation(id: string): Promise<void> {
  try {
    await request(conversationPath(id), { method: 'DELETE' })
  } catch (error) {
    // Already gone is what was asked for.
    if (!(error instanceof ApiError && error.code === 'not_found')) throw error
  }
}

export async function importConversation(payload: ImportPayload) {
  await request('/api/conversations/import', json('POST', payload))
}

/**
 * Sends a message. Once this resolves, the server has stored the message, and
 * the result yields the reply as it is generated. Sending the latest message
 * again replaces its reply.
 */
export async function sendMessage(
  conversationId: string,
  message: { id: string; replyId: string; content: string },
  signal: AbortSignal,
): Promise<AsyncGenerator<StreamEvent>> {
  const { id, replyId, content } = message
  const response = await request(`${conversationPath(conversationId)}/messages`, {
    ...json('POST', { id, reply_id: replyId, content }),
    signal,
  })
  return readReply(response, signal)
}

/** Throws unless the reply completes. */
async function* readReply(
  response: Response,
  signal: AbortSignal,
): AsyncGenerator<StreamEvent> {
  if (!response.body) throw interrupted()

  const reader = response.body.getReader()
  const decoder = new TextDecoder()
  let buffer = ''
  try {
    while (true) {
      const chunk = await reader.read().catch((error: unknown) => {
        throw signal.aborted ? error : interrupted()
      })
      if (chunk.done) throw interrupted()
      buffer += decoder.decode(chunk.value, { stream: true })
      const lines = buffer.split('\n')
      buffer = lines.pop() ?? ''
      for (const line of lines) {
        const event = JSON.parse(line) as
          | StreamEvent
          | ({ type: 'error' } & ApiErrorInfo)
        if (event.type === 'error') throw new ApiError(event)
        yield event
        if (event.type === 'done') return
      }
    }
  } finally {
    void reader.cancel().catch(() => {})
  }
}
