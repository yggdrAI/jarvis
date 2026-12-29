import { useEffect, useState, useSyncExternalStore } from 'react'

function usePersisted(key: string, initial: string) {
  const [value, setValue] = useState(() => localStorage.getItem(key) ?? initial)
  useEffect(() => {
    try {
      localStorage.setItem(key, value)
    } catch {
      // Storage is full. The preference still applies until reload.
    }
  }, [key, value])
  return [value, setValue] as const
}

export function useTheme() {
  const [stored, setTheme] = usePersisted('jarvis.theme', 'dark')
  const theme: 'dark' | 'light' = stored === 'light' ? 'light' : 'dark'
  useEffect(() => {
    document.documentElement.dataset.theme = theme
  }, [theme])
  return {
    theme,
    toggleTheme: () => setTheme(theme === 'dark' ? 'light' : 'dark'),
  }
}

export function useSidebarCollapsed() {
  const [value, setValue] = usePersisted('jarvis.sidebar', 'expanded')
  return [
    value === 'collapsed',
    (collapsed: boolean) => setValue(collapsed ? 'collapsed' : 'expanded'),
  ] as const
}

const narrow = window.matchMedia('(max-width: 767px)')

export function useIsNarrow() {
  return useSyncExternalStore(
    (notify) => {
      narrow.addEventListener('change', notify)
      return () => narrow.removeEventListener('change', notify)
    },
    () => narrow.matches,
  )
}
