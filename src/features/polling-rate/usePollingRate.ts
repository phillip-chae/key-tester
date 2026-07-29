import { useEffect, useRef, useState } from 'react'
import { useLocalStorage } from '../../lib/useLocalStorage'
import type { HistoryEntry } from '../../types'

export const TEST_DURATION_MS = 3000
const MAX_GAP_MS = 100 // ignore pauses where the mouse briefly stopped moving

interface PollingResult {
  avgHz: number
  maxHz: number
  sampleCount: number
}

export function usePollingRate() {
  const [isRunning, setIsRunning] = useState(false)
  const [timeLeft, setTimeLeft] = useState(TEST_DURATION_MS)
  const [liveHz, setLiveHz] = useState<number | null>(null)
  const [result, setResult] = useState<PollingResult | null>(null)
  const [history, setHistory] = useLocalStorage<HistoryEntry[]>('keytester.pollingRate.history', [])

  const lastMoveRef = useRef<number | null>(null)
  const intervalsRef = useRef<number[]>([])
  const startTimeRef = useRef(0)
  const rafRef = useRef<number | null>(null)

  const finishTest = () => {
    if (rafRef.current) cancelAnimationFrame(rafRef.current)
    setIsRunning(false)
    setTimeLeft(0)

    const samples = intervalsRef.current
    if (samples.length < 5) {
      setResult({ avgHz: 0, maxHz: 0, sampleCount: samples.length })
      return
    }

    const avgInterval = samples.reduce((a, b) => a + b, 0) / samples.length
    const minInterval = Math.min(...samples)
    const avgHz = Math.round(1000 / avgInterval)
    const maxHz = Math.round(1000 / minInterval)

    setResult({ avgHz, maxHz, sampleCount: samples.length })
    setHistory((prev) => [...prev, { id: crypto.randomUUID(), value: avgHz, date: Date.now() }])
  }

  const startTest = () => {
    setResult(null)
    setLiveHz(null)
    intervalsRef.current = []
    lastMoveRef.current = null
    startTimeRef.current = performance.now()
    setTimeLeft(TEST_DURATION_MS)
    setIsRunning(true)

    const tick = () => {
      const elapsed = performance.now() - startTimeRef.current
      const remaining = TEST_DURATION_MS - elapsed
      if (remaining <= 0) {
        finishTest()
      } else {
        setTimeLeft(remaining)
        rafRef.current = requestAnimationFrame(tick)
      }
    }
    rafRef.current = requestAnimationFrame(tick)
  }

  const handleMouseMove = () => {
    if (!isRunning) return
    const now = performance.now()
    if (lastMoveRef.current !== null) {
      const gap = now - lastMoveRef.current
      if (gap > 0 && gap <= MAX_GAP_MS) {
        intervalsRef.current.push(gap)
        const recent = intervalsRef.current.slice(-20)
        const avg = recent.reduce((a, b) => a + b, 0) / recent.length
        setLiveHz(Math.round(1000 / avg))
      }
    }
    lastMoveRef.current = now
  }

  useEffect(
    () => () => {
      if (rafRef.current) cancelAnimationFrame(rafRef.current)
    },
    [],
  )

  const clearHistory = () => setHistory([])
  const deleteEntry = (id: string) => setHistory((prev) => prev.filter((entry) => entry.id !== id))

  return {
    isRunning,
    timeLeft,
    liveHz,
    result,
    startTest,
    handleMouseMove,
    history,
    clearHistory,
    deleteEntry,
  }
}
