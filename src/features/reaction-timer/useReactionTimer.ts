import { useEffect, useRef, useState } from 'react'
import { useLocalStorage } from '../../lib/useLocalStorage'
import type { HistoryEntry } from '../../types'

export type GameState = 'idle' | 'waiting' | 'ready' | 'result' | 'early'
export type InputMode = 'mouse' | 'space' | 'any'

const MIN_DELAY_MS = 2000
const MAX_DELAY_MS = 5000

export function useReactionTimer() {
  const [inputMode, setInputMode] = useState<InputMode>('mouse')
  const [isConfigOpen, setIsConfigOpen] = useState(false)
  const [history, setHistory] = useLocalStorage<HistoryEntry[]>('keytester.reactionTimer.history', [])

  const [gameState, setGameState] = useState<GameState>('idle')
  const [resultTime, setResultTime] = useState(0)

  const timeoutRef = useRef<number | null>(null)
  const startTimeRef = useRef(0)

  useEffect(
    () => () => {
      if (timeoutRef.current) clearTimeout(timeoutRef.current)
    },
    [],
  )

  const startGame = () => {
    setGameState('waiting')
    setResultTime(0)
    if (timeoutRef.current) clearTimeout(timeoutRef.current)
    const delay = Math.random() * (MAX_DELAY_MS - MIN_DELAY_MS) + MIN_DELAY_MS
    timeoutRef.current = window.setTimeout(() => {
      setGameState('ready')
      startTimeRef.current = performance.now()
    }, delay)
  }

  const trigger = () => {
    if (gameState === 'idle' || gameState === 'result' || gameState === 'early') {
      startGame()
    } else if (gameState === 'waiting') {
      if (timeoutRef.current) clearTimeout(timeoutRef.current)
      setGameState('early')
    } else if (gameState === 'ready') {
      const reactionTime = Math.round(performance.now() - startTimeRef.current)
      setResultTime(reactionTime)
      setGameState('result')
      setHistory((prev) => [...prev, { id: crypto.randomUUID(), value: reactionTime, date: Date.now() }])
    }
  }

  // Re-bound on every state change so the closures below always see the latest gameState/inputMode.
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (isConfigOpen) return
      if (gameState === 'idle' || gameState === 'result' || gameState === 'early') return

      if (inputMode === 'space' && e.code === 'Space') {
        e.preventDefault()
        trigger()
      } else if (inputMode === 'any') {
        e.preventDefault()
        trigger()
      }
    }

    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [gameState, inputMode, isConfigOpen])

  const handlePadClick = () => {
    if (isConfigOpen) return
    if (inputMode === 'mouse' || inputMode === 'any') {
      trigger()
    } else if (inputMode === 'space' && (gameState === 'idle' || gameState === 'result' || gameState === 'early')) {
      // Mouse can always start/restart, even in Spacebar-only mode.
      trigger()
    }
  }

  const clearHistory = () => setHistory([])
  const deleteEntry = (id: string) => setHistory((prev) => prev.filter((entry) => entry.id !== id))

  return {
    inputMode,
    setInputMode,
    isConfigOpen,
    setIsConfigOpen,
    history,
    gameState,
    resultTime,
    handlePadClick,
    clearHistory,
    deleteEntry,
  }
}
