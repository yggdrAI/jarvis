import { ArrowDown } from 'lucide-react'
import { useLayoutEffect, useRef, useState } from 'react'
import type { Message } from '../lib/conversations'
import { ChatMessage } from './ChatMessage'

const NEAR_BOTTOM_PX = 80

interface Props {
  messages: Message[]
  canRetry: boolean
  onRetry: () => void
}

export function MessageList({ messages, canRetry, onRetry }: Props) {
  const scroller = useRef<HTMLDivElement>(null)
  // Follow the reply until the reader scrolls away from the end.
  const [following, setFollowing] = useState(true)
  const lastUserId = messages.findLast((m) => m.role === 'user')?.id
  const [seenUserId, setSeenUserId] = useState(lastUserId)
  if (lastUserId !== seenUserId) {
    setSeenUserId(lastUserId)
    setFollowing(true)
  }

  const toEnd = () => {
    const element = scroller.current
    if (element) element.scrollTop = element.scrollHeight
  }

  useLayoutEffect(() => {
    if (following) toEnd()
  }, [messages, following])

  const onScroll = () => {
    const element = scroller.current
    if (!element) return
    const distance =
      element.scrollHeight - element.scrollTop - element.clientHeight
    setFollowing(distance < NEAR_BOTTOM_PX)
  }

  const last = messages.at(-1)
  return (
    <div className="relative min-h-0 flex-1">
      <div
        ref={scroller}
        onScroll={onScroll}
        tabIndex={0}
        role="region"
        aria-label="Conversation"
        className="h-full overflow-y-auto px-4 -outline-offset-2 sm:px-6"
      >
        <div className="mx-auto flex max-w-3xl flex-col gap-7 pt-6 pb-8">
          {messages.map((message) => (
            <ChatMessage
              key={message.id}
              message={message}
              onRetry={canRetry && message === last ? onRetry : undefined}
            />
          ))}
        </div>
      </div>
      <p role="status" className="sr-only">
        {last?.status === 'streaming'
          ? 'JARVIS is replying'
          : last?.status === 'done' && last.role === 'assistant'
            ? 'Reply finished'
            : ''}
      </p>
      {!following && (
        <button
          type="button"
          onClick={() => setFollowing(true)}
          className="absolute bottom-3 left-1/2 flex -translate-x-1/2 items-center gap-1.5 rounded-full border border-line bg-raised px-3.5 py-1.5 text-sm text-muted shadow-lg transition-colors hover:text-ink"
        >
          <ArrowDown size={14} aria-hidden="true" />
          Latest
        </button>
      )}
    </div>
  )
}
