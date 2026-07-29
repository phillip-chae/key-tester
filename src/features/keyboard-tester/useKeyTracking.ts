import { useEffect, useState } from 'react'

export function useKeyTracking() {
  const [activeKeys, setActiveKeys] = useState<Set<string>>(new Set())
  const [testedKeys, setTestedKeys] = useState<Set<string>>(new Set())

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      e.preventDefault() // prevent scrolling on space/arrows while testing
      setActiveKeys((prev) => (prev.has(e.code) ? prev : new Set(prev).add(e.code)))
      setTestedKeys((prev) => (prev.has(e.code) ? prev : new Set(prev).add(e.code)))
    }

    const handleKeyUp = (e: KeyboardEvent) => {
      e.preventDefault()
      setActiveKeys((prev) => {
        if (!prev.has(e.code)) return prev
        const next = new Set(prev)
        next.delete(e.code)
        return next
      })
    }

    window.addEventListener('keydown', handleKeyDown)
    window.addEventListener('keyup', handleKeyUp)
    return () => {
      window.removeEventListener('keydown', handleKeyDown)
      window.removeEventListener('keyup', handleKeyUp)
    }
  }, [])

  const resetTested = () => setTestedKeys(new Set())

  return { activeKeys, testedKeys, resetTested }
}
