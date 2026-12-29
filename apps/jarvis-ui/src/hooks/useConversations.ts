import { useCallback, useEffect, useRef, useState } from 'react'
import {
  ApiError,
  deleteConversation,
  getConversation,
  importConversation,
  listConversations,
  renameConversation,
  unpairBrowser,
} from '../lib/api'
import {
  hasForeignReply,
  mergeList,
  mergeLoaded,
  type Conversation,
} from '../lib/conversations'
import { moveToServer } from '../lib/storage'

const FOREIGN_REPLY_POLL_MS = 1000

const messageOf = (error: unknown) =>
  error instanceof ApiError ? error.message : 'Something went wrong.'

/** Conversations as the server has them, plus whatever it lacks so far. */
export function useConversations(
  apiUp: boolean,
  currentId: string | null,
  generatingId: string | null,
) {
  const [conversations, setConversations] = useState<Conversation[]>([])
  const [ready, setReady] = useState(false)
  const [notice, setNotice] = useState<string | null>(null)
  const [loadError, setLoadError] = useState<{
    id: string
    message: string
  } | null>(null)
  const [attempt, setAttempt] = useState(0)
  const channel = useRef<BroadcastChannel | null>(null)
  /** Counts starts and ends of changes, to spot lists fetched around one. */
  const changes = useRef(0)
  const generating = useRef(generatingId)
  useEffect(() => {
    generating.current = generatingId
  }, [generatingId])

  const update = useCallback(
    (id: string, change: (conversation: Conversation) => Conversation) =>
      setConversations((all) => all.map((c) => (c.id === id ? change(c) : c))),
    [],
  )

  /** Call before and after changing something on the server. */
  const noteChange = useCallback(() => {
    changes.current += 1
    channel.current?.postMessage(null)
  }, [])

  const sync = useCallback(async () => {
    try {
      const left = await moveToServer(window.localStorage, importConversation)
      let list
      let seen
      do {
        seen = changes.current
        list = await listConversations()
      } while (seen !== changes.current)
      const summaries = list
      setConversations((all) => mergeList(all, summaries, generating.current))
      setReady(true)
      setNotice(
        left > 0
          ? `${left} older ${left === 1 ? 'chat' : 'chats'} couldn't be moved to JARVIS core. Nothing was deleted from this browser's storage.`
          : null,
      )
    } catch (error) {
      setNotice(messageOf(error))
    }
  }, [])

  // Also runs when the API comes back after being away.
  useEffect(() => {
    if (!apiUp) return
    void sync()
    if (typeof BroadcastChannel === 'undefined') return
    const tabs = new BroadcastChannel('jarvis.conversations')
    tabs.onmessage = () => void sync()
    channel.current = tabs
    return () => {
      channel.current = null
      tabs.close()
    }
  }, [apiUp, sync])

  const current = conversations.find((c) => c.id === currentId) ?? null
  const foreign = current !== null && hasForeignReply(current, generatingId)
  const needsLoad =
    current !== null &&
    !current.unsaved &&
    current.id !== generatingId &&
    (!current.messages || current.stale || foreign)

  useEffect(() => {
    if (!apiUp || !needsLoad || !current) return
    const { id } = current
    let cancelled = false
    const load = async () => {
      try {
        const loaded = await getConversation(id)
        if (cancelled) return
        setLoadError(null)
        update(id, (c) => mergeLoaded(c, loaded))
      } catch (error) {
        if (cancelled) return
        if (error instanceof ApiError && error.code === 'not_found')
          setConversations((all) => all.filter((c) => c.id !== id))
        else setLoadError({ id, message: messageOf(error) })
      }
    }
    const wait = foreign && !current.stale ? FOREIGN_REPLY_POLL_MS : 0
    const timer = window.setTimeout(() => void load(), wait)
    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [apiUp, needsLoad, current, foreign, attempt, update])

  const reload = () => {
    setLoadError(null)
    setAttempt((n) => n + 1)
  }

  async function rename(id: string, title: string) {
    const before = conversations.find((c) => c.id === id)
    if (!before) return
    setNotice(null)
    update(id, (c) => ({ ...c, title }))
    if (before.unsaved) return
    noteChange()
    try {
      const saved = await renameConversation(id, title)
      update(id, (c) => ({ ...c, title: saved.title }))
    } catch (error) {
      update(id, (c) => ({ ...c, title: before.title }))
      setNotice(`Couldn't rename the chat. ${messageOf(error)}`)
    } finally {
      noteChange()
    }
  }

  /** `stopped` resolves once nothing is being generated in the conversation. */
  async function remove(id: string, stopped: Promise<void>) {
    const before = conversations.find((c) => c.id === id)
    if (!before) return
    const hide = () => setConversations((all) => all.filter((c) => c.id !== id))
    setNotice(null)
    hide()
    noteChange()
    try {
      await stopped
      await deleteConversation(id)
      // A list fetched before the deletion may have brought it back.
      hide()
    } catch (error) {
      if (!before.unsaved) {
        setConversations((all) => [
          ...all.filter((c) => c.id !== id),
          { ...before, stale: true },
        ])
        setNotice(`Couldn't delete the chat. ${messageOf(error)}`)
      }
    } finally {
      noteChange()
    }
  }

  /** Resolves to whether this browser's access was ended. */
  async function unpair() {
    setNotice(null)
    try {
      await unpairBrowser()
      return true
    } catch (error) {
      if (error instanceof ApiError && error.code === 'unauthorized') return true
      setNotice(`Couldn't unpair this browser. ${messageOf(error)}`)
      return false
    }
  }

  return {
    conversations,
    setConversations,
    update,
    noteChange,
    current,
    ready,
    notice,
    loadError: loadError?.id === currentId ? loadError.message : null,
    reload,
    rename,
    remove,
    unpair,
  }
}
