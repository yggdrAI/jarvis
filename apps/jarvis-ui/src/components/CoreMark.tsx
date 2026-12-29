import { useId } from 'react'

interface Props {
  size: number
  /** Turns while JARVIS is working. */
  active?: boolean
}

export function CoreMark({ size, active = false }: Props) {
  const gradient = useId()
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      aria-hidden="true"
      className={`shrink-0 ${active ? 'core-active' : ''}`}
    >
      <defs>
        <linearGradient
          id={gradient}
          x1="4"
          y1="4"
          x2="28"
          y2="28"
          gradientUnits="userSpaceOnUse"
        >
          <stop stopColor="var(--accent)" />
          <stop offset="1" stopColor="var(--electric)" />
        </linearGradient>
      </defs>
      <path
        className="core-ring"
        d="M16 3a13 13 0 0 1 11.26 6.5M29 16a13 13 0 0 1-19.5 11.26M4.74 22.5A13 13 0 0 1 9.5 4.74"
        stroke={`url(#${gradient})`}
        strokeWidth="2"
        strokeLinecap="round"
      />
      <circle
        className="core-dot"
        cx="16"
        cy="16"
        r="5"
        fill={`url(#${gradient})`}
      />
    </svg>
  )
}
