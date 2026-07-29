import { useEffect, useRef, useState } from 'react'
import { useLocalStorage } from '../../lib/useLocalStorage'
import type { HistoryEntry } from '../../types'

export const TEST_DURATION_MS = 2000
const COMMON_RATES = [30, 60, 75, 90, 120, 144, 165, 180, 240, 360]
const WARMUP_FRAMES = 5

interface RefreshResult {
  rawHz: number
  snappedHz: number
  frameCount: number
}

function snapToCommonRate(hz: number): number {
  return COMMON_RATES.reduce((closest, rate) => (Math.abs(rate - hz) < Math.abs(closest - hz) ? rate : closest))
}

export function useRefreshRate() {
  const [isRunning, setIsRunning] = useState(false)
  const [progress, setProgress] = useState(0)
  const [result, setResult] = useState<RefreshResult | null>(null)
  const [history, setHistory] = useLocalStorage<HistoryEntry[]>('keytester.refreshRate.history', [])

  const framesRef = useRef<number[]>([])
  const startRef = useRef(0)
  const rafRef = useRef<number | null>(null)

  const finish = () => {
    setIsRunning(false)
    setProgress(1)

    const frames = framesRef.current.slice(WARMUP_FRAMES, -1)
    if (frames.length < 10) {
      setResult({ rawHz: 0, snappedHz: 0, frameCount: frames.length })
      return
    }

    const deltas: number[] = []
    for (let i = 1; i < frames.length; i++) {
      deltas.push(frames[i] - frames[i - 1])
    }

    const sorted = [...deltas].sort((a, b) => a - b)
    const trimCount = Math.floor(sorted.length * 0.1)
    const trimmed = sorted.slice(trimCount, sorted.length - trimCount)
    const avgDelta = trimmed.reduce((a, b) => a + b, 0) / trimmed.length
    const rawHz = 1000 / avgDelta
    const snappedHz = snapToCommonRate(rawHz)

    setResult({ rawHz: Math.round(rawHz * 10) / 10, snappedHz, frameCount: frames.length })
    setHistory((prev) => [...prev, { id: crypto.randomUUID(), value: snappedHz, date: Date.now() }])
  }

  const startTest = () => {
    setResult(null)
    setProgress(0)
    framesRef.current = []
    setIsRunning(true)
    startRef.current = performance.now()

    const loop = (timestamp: number) => {
      framesRef.current.push(timestamp)
      const elapsed = timestamp - startRef.current
      setProgress(Math.min(1, elapsed / TEST_DURATION_MS))
      if (elapsed < TEST_DURATION_MS) {
        rafRef.current = requestAnimationFrame(loop)
      } else {
        finish()
      }
    }
    rafRef.current = requestAnimationFrame(loop)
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
    progress,
    result,
    startTest,
    history,
    clearHistory,
    deleteEntry,
  }
}
