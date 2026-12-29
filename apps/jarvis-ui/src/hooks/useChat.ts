import { useCallback, useRef, useState } from 'react'
import { ApiError, createConversation, sendMessage } from '../lib/api'
import {
  titleFrom,
  type Conversation,
  type Message,
} from '../lib/conversations'
import { withRun } from '../lib/system'
import { useConversations } from './useConversations'

/** Tokens arrive faster than they are worth rendering. */
const RENDER_INTERVAL_MS = 40

interface Generation {
  conversationId: string
  controller: AbortController
  finished: Promise<void>
}

export function useChat(apiUp: boolean) {
  // Null is a new conversation, which exists only once something is sent.
  const [currentId, setCurrentId] = useState<string | null>(null)
  const [generatingId, setGeneratingId] = useState<string | null>(null)
  const generation = useRef<Generation | null>(null)
  const {
    setConversations,
    update,
    noteChange,
    remove: removeConversation,
    ...state
  } = useConversations(apiUp, currentId, generatingId)
  const { current } = state

  /** Sends a message as the last one in a conversation, and reads the reply. */
  function generate(
    conversation: Conversation,
    before: Message[],
    message: Message,
  ) {
    if (generation.current) return
    const controller = new AbortController()
    generation.current = {
      conversationId: conversation.id,
      controller,
      finished: run(conversation, before, message, controller.signal).finally(
        () => {
          generation.current = null
          setGeneratingId(null)
          noteChange()
        },
      ),
    }
  }

  async function run(
    conversation: Conversation,
    before: Message[],
    message: Message,
    signal: AbortSignal,
  ) {
    const { id } = conversation
    let reply: Message = {
      id: crypto.randomUUID(),
      role: 'assistant',
      content: '',
      status: 'streaming',
    }
    setGeneratingId(id)
    setConversations((all) => [
      ...all.filter((c) => c.id !== id),
      {
        ...conversation,
        updatedAt: Date.now(),
        messages: [...before, message, reply],
      },
    ])

    const replace = (next: Message) =>
      update(id, (c) => ({
        ...c,
        messages: c.messages?.map((m) => (m.id === next.id ? next : m)) ?? null,
      }))
    let timer: number | undefined
    const render = () => {
      window.clearTimeout(timer)
      timer = undefined
      replace(reply)
    }

    const startedAt = performance.now()
    try {
      if (conversation.unsaved) {
        await createConversation(id, conversation.title, signal)
        update(id, (c) => ({ ...c, unsaved: false }))
      }
      const events = await sendMessage(
        id,
        { id: message.id, replyId: reply.id, content: message.content },
        signal,
      )
      replace({ ...message, unsent: false })
      noteChange()
      for await (const event of events) {
        if (event.type === 'thinking') {
          reply = { ...reply, thinking: (reply.thinking ?? '') + event.text }
        } else if (event.type === 'tool') {
          reply = { ...reply, runs: withRun(reply.runs ?? [], event.run) }
        } else if (event.type === 'content') {
          reply = {
            ...reply,
            content: reply.content + event.text,
            thinkingMs: reply.thinkingMs ?? performance.now() - startedAt,
          }
        } else {
          reply = {
            ...reply,
            status: 'done',
            cutOff: event.reason === 'length',
            stats: {
              tokens: event.output_tokens,
              tokensPerSecond: event.tokens_per_second,
            },
          }
        }
        timer ??= window.setTimeout(render, RENDER_INTERVAL_MS)
      }
    } catch (error) {
      reply = signal.aborted
        ? { ...reply, status: 'stopped' }
        : {
            ...reply,
            status: 'error',
            error:
              error instanceof ApiError
                ? error.message
                : 'Something went wrong while reading the reply.',
          }
    }
    render()
  }

  function send(text: string) {
    const messages = current?.messages ?? []
    // The server never got an unsent message, so it goes along with this one.
    const at = messages.findIndex((m) => m.unsent)
    const before = at < 0 ? messages : messages.slice(0, at)
    const content = at < 0 ? text : `${messages[at].content}\n\n${text}`

    const conversation = current ?? {
      id: crypto.randomUUID(),
      title: titleFrom(text),
      updatedAt: 0,
      messages: [],
      unsaved: true,
    }
    setCurrentId(conversation.id)
    generate(conversation, before, {
      id: crypto.randomUUID(),
      role: 'user',
      content,
      status: 'done',
      unsent: true,
    })
  }

  /** Discards the last reply and asks for another. */
  function retry() {
    if (!current?.messages) return
    const { messages } = current
    const at = messages.findLastIndex((m) => m.role === 'user')
    if (at >= 0) generate(current, messages.slice(0, at), messages[at])
  }

  const stop = useCallback(() => generation.current?.controller.abort(), [])

  function remove(id: string) {
    const running = generation.current
    const here = running?.conversationId === id
    if (here) stop()
    if (currentId === id) setCurrentId(null)
    void removeConversation(id, here ? running.finished : Promise.resolve())
  }

  return {
    ...state,
    generatingId,
    select: setCurrentId,
    send,
    retry,
    stop,
    remove,
  }
}
