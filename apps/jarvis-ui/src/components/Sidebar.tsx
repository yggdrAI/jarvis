import {
  Gauge,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  Pencil,
  SquarePen,
  Sun,
  Unplug,
  Trash2,
} from 'lucide-react'
import { useRef, useState, type ReactNode } from 'react'
import { groupByAge, type ConversationSummary } from '../lib/conversations'
import { CoreMark } from './CoreMark'
import { IconButton } from './IconButton'

const MAX_TITLE_CHARS = 200

/** Takes no room until the row is hovered, focused or on a touch screen. */
const ROW_ACTION =
  'w-0! overflow-hidden group-focus-within:w-8! group-hover:w-8! pointer-coarse:w-8!'

function TitleInput({
  title,
  onDone,
}: {
  title: string
  /** Null if the title should stay as it is. */
  onDone: (title: string | null) => void
}) {
  const [value, setValue] = useState(title)
  // Closing the input also blurs it, which must not save a second time.
  const finished = useRef(false)

  const finish = (save: boolean) => {
    if (finished.current) return
    finished.current = true
    const clean = value.trim()
    onDone(save && clean && clean !== title ? clean : null)
  }

  return (
    <input
      autoFocus
      aria-label="Chat name"
      value={value}
      maxLength={MAX_TITLE_CHARS}
      onChange={(event) => setValue(event.target.value)}
      onFocus={(event) => event.target.select()}
      onBlur={() => finish(true)}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing) return
        if (event.key === 'Enter') finish(true)
        if (event.key === 'Escape') {
          event.stopPropagation()
          finish(false)
        }
      }}
      className="w-full rounded-lg border border-accent bg-canvas px-3 py-1.5 text-sm outline-none"
    />
  )
}

interface RowProps {
  conversation: ConversationSummary
  selected: boolean
  generating: boolean
  onSelect: () => void
  onRename: (title: string) => void
  onDelete: () => void
}

function Row({
  conversation,
  selected,
  generating,
  onSelect,
  onRename,
  onDelete,
}: RowProps) {
  const [confirming, setConfirming] = useState(false)
  const [renaming, setRenaming] = useState(false)

  if (renaming) {
    return (
      <li>
        <TitleInput
          title={conversation.title}
          onDone={(title) => {
            setRenaming(false)
            if (title) onRename(title)
          }}
        />
      </li>
    )
  }

  if (confirming) {
    return (
      <li
        className="flex items-center gap-1 rounded-lg bg-hover py-1 pr-1 pl-3 text-sm"
        onKeyDown={(event) => {
          if (event.key !== 'Escape') return
          event.stopPropagation()
          setConfirming(false)
        }}
      >
        <span className="mr-auto">Delete chat?</span>
        <button
          type="button"
          autoFocus
          onClick={() => setConfirming(false)}
          className="rounded-md px-2 py-1 text-muted hover:text-ink"
        >
          Keep
        </button>
        <button
          type="button"
          onClick={onDelete}
          aria-label={`Delete ${conversation.title}`}
          className="rounded-md px-2 py-1 font-medium text-danger hover:bg-hover"
        >
          Delete
        </button>
      </li>
    )
  }

  return (
    <li
      className={`group flex items-center rounded-lg transition-colors ${
        selected ? 'bg-hover text-ink' : 'text-muted hover:bg-hover hover:text-ink'
      }`}
    >
      <button
        type="button"
        onClick={onSelect}
        aria-current={selected ? 'page' : undefined}
        title={conversation.title}
        className="flex min-w-0 flex-1 items-center gap-2 rounded-lg px-3 py-2 text-left text-sm"
      >
        <span className="truncate">{conversation.title}</span>
        {generating && <CoreMark size={14} active />}
      </button>
      <IconButton
        icon={Pencil}
        label={`Rename ${conversation.title}`}
        onClick={() => setRenaming(true)}
        className={ROW_ACTION}
      />
      <IconButton
        icon={Trash2}
        label={`Delete ${conversation.title}`}
        onClick={() => setConfirming(true)}
        className={ROW_ACTION}
      />
    </li>
  )
}

function Footer({
  onUnpair,
  children,
}: {
  onUnpair: () => void
  children: ReactNode
}) {
  const [confirming, setConfirming] = useState(false)
  return (
    <div className="flex items-center gap-1 border-t border-line py-2 pr-2.5 pl-5 text-xs">
      {confirming ? (
        <>
          <span className="mr-auto">Unpair this browser?</span>
          <button
            type="button"
            autoFocus
            onClick={() => setConfirming(false)}
            className="rounded-md px-2 py-2.5 text-muted hover:text-ink"
          >
            Keep
          </button>
          <button
            type="button"
            onClick={() => {
              setConfirming(false)
              onUnpair()
            }}
            className="rounded-md px-2 py-2.5 font-medium text-danger hover:bg-hover"
          >
            Unpair
          </button>
        </>
      ) : (
        <>
          <span className="mr-auto text-faint">Stored on this computer</span>
          <IconButton
            icon={Unplug}
            label="Unpair this browser"
            onClick={() => setConfirming(true)}
          />
          {children}
        </>
      )}
    </div>
  )
}

interface Props {
  conversations: ConversationSummary[]
  /** Shown while there are no conversations to list. */
  emptyText: string
  currentId: string | null
  generatingId: string | null
  /** Overlays the chat on small screens instead of sitting beside it. */
  drawer: boolean
  open: boolean
  onOpenChange: (open: boolean) => void
  onSelect: (id: string | null) => void
  /** The command center is showing instead of a chat. */
  systemOpen: boolean
  onOpenSystem: () => void
  onRename: (id: string, title: string) => void
  onDelete: (id: string) => void
  theme: 'dark' | 'light'
  onToggleTheme: () => void
  onUnpair: () => void
}

export function Sidebar({
  conversations,
  emptyText,
  currentId,
  generatingId,
  drawer,
  open,
  onOpenChange,
  onSelect,
  systemOpen,
  onOpenSystem,
  onRename,
  onDelete,
  theme,
  onToggleTheme,
  onUnpair,
}: Props) {
  const themeButton = (
    <IconButton
      icon={theme === 'dark' ? Sun : Moon}
      label={theme === 'dark' ? 'Use light theme' : 'Use dark theme'}
      onClick={onToggleTheme}
    />
  )

  if (!drawer && !open) {
    return (
      <nav
        aria-label="Conversations"
        className="flex w-14 shrink-0 flex-col items-center gap-1 border-r border-line bg-panel py-2.5"
      >
        <IconButton
          icon={PanelLeftOpen}
          label="Expand sidebar"
          aria-expanded={false}
          onClick={() => onOpenChange(true)}
        />
        <IconButton
          icon={SquarePen}
          label="New chat"
          onClick={() => onSelect(null)}
        />
        <IconButton
          icon={Gauge}
          label="Command center"
          aria-current={systemOpen ? 'page' : undefined}
          onClick={onOpenSystem}
          className={systemOpen ? 'bg-hover text-ink' : ''}
        />
        <div className="mt-auto">{themeButton}</div>
      </nav>
    )
  }

  return (
    <>
      {drawer && open && (
        <div
          aria-hidden="true"
          onClick={() => onOpenChange(false)}
          className="fixed inset-0 z-10 bg-black/50"
        />
      )}
      <nav
        aria-label="Conversations"
        inert={!open}
        className={`flex w-66 shrink-0 flex-col border-r border-line bg-panel ${
          drawer
            ? `fixed inset-y-0 left-0 z-20 transition-transform duration-200 ${open ? '' : '-translate-x-full'}`
            : ''
        }`}
      >
        <div className="flex h-14 items-center gap-2.5 pr-2.5 pl-4">
          <CoreMark size={22} />
          <span className="font-semibold tracking-wide">JARVIS</span>
          <IconButton
            icon={PanelLeftClose}
            label={drawer ? 'Close sidebar' : 'Collapse sidebar'}
            aria-expanded
            onClick={() => onOpenChange(false)}
            className="ml-auto"
          />
        </div>
        <div className="px-2.5 pb-2">
          <button
            type="button"
            onClick={() => onSelect(null)}
            className="flex w-full items-center gap-2.5 rounded-lg border border-line px-3 py-2 text-sm font-medium transition-colors hover:bg-hover"
          >
            <SquarePen size={16} strokeWidth={1.75} aria-hidden="true" />
            New chat
          </button>
          <button
            type="button"
            onClick={onOpenSystem}
            aria-current={systemOpen ? 'page' : undefined}
            className={`mt-1.5 flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm transition-colors hover:bg-hover hover:text-ink ${
              systemOpen ? 'bg-hover text-ink' : 'text-muted'
            }`}
          >
            <Gauge size={16} strokeWidth={1.75} aria-hidden="true" />
            Command center
          </button>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto px-2.5 pb-4">
          {conversations.length === 0 && (
            <p className="px-3 pt-4 text-sm text-faint">
              {emptyText}
            </p>
          )}
          {groupByAge(conversations).map((group) => (
            <section key={group.label} aria-label={group.label}>
              <h2 className="px-3 pt-4 pb-1.5 text-xs text-faint">
                {group.label}
              </h2>
              <ul className="flex flex-col gap-0.5">
                {group.conversations.map((conversation) => (
                  <Row
                    key={conversation.id}
                    conversation={conversation}
                    selected={conversation.id === currentId}
                    generating={conversation.id === generatingId}
                    onSelect={() => onSelect(conversation.id)}
                    onRename={(title) => onRename(conversation.id, title)}
                    onDelete={() => onDelete(conversation.id)}
                  />
                ))}
              </ul>
            </section>
          ))}
        </div>
        <Footer onUnpair={onUnpair}>{themeButton}</Footer>
      </nav>
    </>
  )
}
