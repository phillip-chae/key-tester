import { useEffect, useState } from 'react'

const STORAGE_KEY = 'keytester.sidebarOpen'
const DESKTOP_QUERY = '(min-width: 768px)'

function readInitialOpen(): boolean {
  if (typeof window === 'undefined') return true
  const stored = window.localStorage.getItem(STORAGE_KEY)
  if (stored !== null) return stored === 'true'
  // No preference saved yet — default open on desktop, closed on mobile
  // so the overlay doesn't cover the screen on a brand-new small viewport.
  return window.matchMedia ? window.matchMedia(DESKTOP_QUERY).matches : true
}

export function useSidebar() {
  const [isOpen, setIsOpen] = useState<boolean>(readInitialOpen)

  useEffect(() => {
    window.localStorage.setItem(STORAGE_KEY, String(isOpen))
  }, [isOpen])

  const toggle = () => setIsOpen((prev) => !prev)
  const close = () => setIsOpen(false)

  return { isOpen, toggle, close }
}
