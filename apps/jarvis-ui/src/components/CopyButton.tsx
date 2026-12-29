import { Check, Copy } from 'lucide-react'
import { useEffect, useState } from 'react'
import { IconButton } from './IconButton'

interface Props {
  label: string
  getText: () => string
}

export function CopyButton({ label, getText }: Props) {
  const [result, setResult] = useState<'copied' | 'failed' | null>(null)

  useEffect(() => {
    if (!result) return
    const timer = window.setTimeout(() => setResult(null), 1800)
    return () => window.clearTimeout(timer)
  }, [result])

  const copy = () =>
    navigator.clipboard.writeText(getText()).then(
      () => setResult('copied'),
      () => setResult('failed'),
    )

  return (
    <IconButton
      icon={result === 'copied' ? Check : Copy}
      label={
        result === 'copied'
          ? 'Copied'
          : result === 'failed'
            ? "Couldn't copy"
            : label
      }
      onClick={copy}
      className="size-8!"
    />
  )
}
