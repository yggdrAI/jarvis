import { useState } from 'react'
import { ApiError, fetchStatus, pairBrowser } from '../lib/api'
import { CopyButton } from './CopyButton'
import { CoreMark } from './CoreMark'

const COMMAND = 'cargo run -p jarvis-api -- pair'

/** Shown until this browser has access, and again once it loses it. */
export function PairingScreen({ onPaired }: { onPaired: () => void }) {
  const [code, setCode] = useState('')
  const [error, setError] = useState<string | null>(null)
  const [pairing, setPairing] = useState(false)

  const submit = async () => {
    if (!code.trim() || pairing) return
    setPairing(true)
    setError(null)
    try {
      await pairBrowser(code)
      await fetchStatus()
      onPaired()
    } catch (reason) {
      const known = reason instanceof ApiError
      setError(
        known && reason.code === 'unauthorized'
          ? 'This browser did not keep the pairing cookie. Allow cookies for this site, then pair with a new code.'
          : known
            ? reason.message
            : 'Something went wrong.',
      )
    } finally {
      setPairing(false)
    }
  }

  return (
    <main className="ambient grid h-dvh place-items-center overflow-y-auto p-5">
      <div className="w-full max-w-md">
        <div className="flex items-center gap-4">
          <CoreMark size={44} active={pairing} />
          <h1 className="text-2xl font-medium tracking-tight">
            Pair this browser
          </h1>
        </div>
        <p className="mt-5 leading-relaxed text-muted">
          JARVIS keeps your chats private, so each browser needs your permission
          once. Run this in the project folder, then enter the code it shows.
        </p>
        <div className="mt-4 flex items-center justify-between gap-2 rounded-xl border border-line bg-panel py-1.5 pr-1.5 pl-4">
          <code className="text-sm wrap-anywhere">{COMMAND}</code>
          <CopyButton label="Copy command" getText={() => COMMAND} />
        </div>
        <form
          className="mt-6"
          onSubmit={(event) => {
            event.preventDefault()
            void submit()
          }}
        >
          <label htmlFor="pairing-code" className="text-sm font-medium">
            Pairing code
          </label>
          <div className="mt-2 flex gap-2.5">
            <input
              id="pairing-code"
              autoFocus
              autoComplete="off"
              autoCapitalize="characters"
              spellCheck={false}
              maxLength={20}
              placeholder="XXXX-XXXX"
              value={code}
              onChange={(event) => setCode(event.target.value)}
              aria-invalid={error !== null}
              aria-describedby={error ? 'pairing-error' : undefined}
              className="min-w-0 flex-1 rounded-xl border border-line bg-raised px-4 py-2.5 font-mono tracking-widest uppercase outline-none placeholder:text-faint focus:border-accent"
            />
            <button
              type="submit"
              disabled={!code.trim() || pairing}
              className="rounded-xl bg-accent-fill px-5 font-medium text-white transition-colors hover:bg-accent-fill-hover disabled:bg-hover disabled:text-faint"
            >
              Pair
            </button>
          </div>
          {error && (
            <p
              id="pairing-error"
              role="alert"
              className="mt-3 text-sm text-danger"
            >
              {error}
            </p>
          )}
        </form>
      </div>
    </main>
  )
}
