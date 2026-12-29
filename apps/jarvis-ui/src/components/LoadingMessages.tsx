interface Props {
  error: string | null
  onRetry: () => void
}

/** Stands in for a conversation that has not arrived from the server. */
export function LoadingMessages({ error, onRetry }: Props) {
  return (
    <div className="mx-auto w-full max-w-204 flex-1 px-4 pt-6 text-sm sm:px-6">
      {error ? (
        <>
          <p role="alert" className="text-danger">
            {error}
          </p>
          <button
            type="button"
            onClick={onRetry}
            className="mt-3 rounded-lg border border-line px-3 py-1.5 font-medium transition-colors hover:bg-hover"
          >
            Load again
          </button>
        </>
      ) : (
        <p role="status" className="text-muted">
          Loading this chat
        </p>
      )}
    </div>
  )
}
