import { Menu } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { CommandCenter } from './components/CommandCenter'
import { Composer } from './components/Composer'
import { ConnectionBadge } from './components/ConnectionBadge'
import { CoreMark } from './components/CoreMark'
import { IconButton } from './components/IconButton'
import { LoadingMessages } from './components/LoadingMessages'
import { MessageList } from './components/MessageList'
import { PairingScreen } from './components/PairingScreen'
import { Sidebar } from './components/Sidebar'
import { useChat } from './hooks/useChat'
import { useConnection, type Connection } from './hooks/useConnection'
import { hasForeignReply } from './lib/conversations'
import {
  useIsNarrow,
  useSidebarCollapsed,
  useTheme,
} from './hooks/usePreferences'

const STARTERS = [
  'Explain how Rust ownership works with a short example',
  'Write a fish function that creates a folder and enters it',
  'Help me plan a focused two-hour study session',
]

export default function App() {
  const { connection, checkNow } = useConnection()
  // Leaving the workspace also clears the chats it holds from memory.
  return connection.state === 'unpaired' ? (
    <PairingScreen onPaired={checkNow} />
  ) : (
    <Workspace connection={connection} onUnpaired={checkNow} />
  )
}

function Workspace({
  connection,
  onUnpaired,
}: {
  connection: Connection
  onUnpaired: () => void
}) {
  const chat = useChat(
    connection.state === 'online' || connection.state === 'degraded',
  )
  const { theme, toggleTheme } = useTheme()
  const narrow = useIsNarrow()
  const [collapsed, setCollapsed] = useSidebarCollapsed()
  const [drawerOpen, setDrawerOpen] = useState(false)
  const [draft, setDraft] = useState('')
  const [systemOpen, setSystemOpen] = useState(false)
  const input = useRef<HTMLTextAreaElement>(null)

  const { current, generatingId } = chat
  const empty = !current
  const notice = connection.problem ?? chat.notice
  const generating = !generatingId
    ? current && hasForeignReply(current, generatingId)
      ? 'other tab'
      : null
    : generatingId === current?.id
      ? 'here'
      : 'other chat'

  useEffect(() => {
    input.current?.focus()
  }, [current?.id, systemOpen])

  useEffect(() => {
    if (!drawerOpen) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setDrawerOpen(false)
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [drawerOpen])

  const select = (id: string | null) => {
    chat.select(id)
    setSystemOpen(false)
    setDrawerOpen(false)
    input.current?.focus()
  }

  return (
    <div className="flex h-dvh overflow-hidden">
      <Sidebar
        conversations={chat.conversations}
        emptyText={
          chat.ready
            ? 'Your chats will be listed here.'
            : connection.state === 'offline'
              ? 'Your chats will appear when JARVIS core is running.'
              : 'Loading your chats'
        }
        currentId={systemOpen ? null : (current?.id ?? null)}
        generatingId={generatingId}
        drawer={narrow}
        open={narrow ? drawerOpen : !collapsed}
        onOpenChange={(open) =>
          narrow ? setDrawerOpen(open) : setCollapsed(!open)
        }
        onSelect={select}
        systemOpen={systemOpen}
        onOpenSystem={() => {
          setSystemOpen(true)
          setDrawerOpen(false)
        }}
        onRename={chat.rename}
        onDelete={chat.remove}
        theme={theme}
        onToggleTheme={toggleTheme}
        onUnpair={async () => {
          if (await chat.unpair()) onUnpaired()
        }}
      />

      <main
        inert={narrow && drawerOpen}
        className="ambient flex min-w-0 flex-1 flex-col"
      >
        <header className="flex h-14 shrink-0 items-center gap-2 px-3 sm:px-5">
          {narrow && (
            <IconButton
              icon={Menu}
              label="Open sidebar"
              aria-expanded={drawerOpen}
              onClick={() => setDrawerOpen(true)}
            />
          )}
          <h1 className="mr-auto truncate text-sm font-medium">
            {systemOpen ? 'Command center' : (current?.title ?? 'New chat')}
          </h1>
          <ConnectionBadge state={connection.state} />
        </header>

        {systemOpen ? (
          <CommandCenter />
        ) : (
        <div
          className={`flex min-h-0 flex-1 flex-col ${empty ? 'justify-center overflow-y-auto pb-[12vh]' : ''}`}
        >
          {current && !current.messages ? (
            <LoadingMessages error={chat.loadError} onRetry={chat.reload} />
          ) : current?.messages ? (
            <MessageList
              key={current.id}
              messages={current.messages}
              canRetry={!generating}
              onRetry={chat.retry}
            />
          ) : (
            <div className="mx-auto mb-7 flex w-full max-w-204 items-center gap-4 px-5 sm:px-7">
              <CoreMark size={44} />
              <p className="text-2xl font-medium tracking-tight text-balance sm:text-3xl">
                What are we working on?
              </p>
            </div>
          )}

          <div className="mx-auto w-full max-w-204 shrink-0 px-3 pb-4 sm:px-6">
            {notice && (
              <p
                role="status"
                className="mb-2.5 px-1 text-sm wrap-anywhere text-warn"
              >
                {notice}
              </p>
            )}
            <Composer
              inputRef={input}
              draft={draft}
              onDraftChange={setDraft}
              connection={connection}
              generating={generating}
              disabled={!empty && !current.messages}
              onSend={chat.send}
              onStop={chat.stop}
            />
          </div>

          {empty && (
            <ul className="mx-auto w-full max-w-204 px-3 sm:px-6">
              {STARTERS.map((starter) => (
                <li key={starter}>
                  <button
                    type="button"
                    onClick={() => {
                      setDraft(starter)
                      input.current?.focus()
                    }}
                    className="w-full rounded-lg px-4 py-2.5 text-left text-sm text-muted transition-colors hover:bg-hover hover:text-ink"
                  >
                    {starter}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
        )}
      </main>
    </div>
  )
}
