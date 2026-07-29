import { useEffect, useRef, useState } from 'react'
import { useLocalStorage } from '../../lib/useLocalStorage'
import type { HistoryEntry } from '../../types'

export type TestDuration = 5 | 10

interface ClickResult {
  cps: number
  clicks: number
}

export function useClickTracking() {
  const [duration, setDuration] = useState<TestDuration>(5)
  const [isRunning, setIsRunning] = useState(false)
  const [timeLeft, setTimeLeft] = useState<number>(duration)
  const [clickCount, setClickCount] = useState(0)
  const [lastInterval, setLastInterval] = useState<number | null>(null)
  const [result, setResult] = useState<ClickResult | null>(null)
  const [history, setHistory] = useLocalStorage<HistoryEntry[]>('keytester.clickSpeed.history', [])

  const startTimeRef = useRef(0)
  const lastClickRef = useRef<number | null>(null)
  const clickCountRef = useRef(0)
  const intervalRef = useRef<number | null>(null)

  const finishTest = () => {
    if (intervalRef.current) {
      clearInterval(intervalRef.current)
      intervalRef.current = null
    }
    setIsRunning(false)
    setTimeLeft(0)
    const cps = Math.round((clickCountRef.current / duration) * 10) / 10
    setResult({ cps, clicks: clickCountRef.current })
    setHistory((prev) => [...prev, { id: crypto.randomUUID(), value: cps, date: Date.now() }])
  }

  const registerClick = () => {
    const now = performance.now()

    if (!isRunning) {
      setResult(null)
      setIsRunning(true)
      setTimeLeft(duration)
      startTimeRef.current = now
      clickCountRef.current = 0
      lastClickRef.current = null

      intervalRef.current = window.setInterval(() => {
        const elapsed = (performance.now() - startTimeRef.current) / 1000
        const remaining = duration - elapsed
        if (remaining <= 0) {
          finishTest()
        } else {
          setTimeLeft(remaining)
        }
      }, 50)
    }

    if (lastClickRef.current !== null) {
      setLastInterval(Math.round(now - lastClickRef.current))
    }
    lastClickRef.current = now
    clickCountRef.current += 1
    setClickCount(clickCountRef.current)
  }

  const changeDuration = (next: TestDuration) => {
    if (isRunning) return
    setDuration(next)
    setTimeLeft(next)
    setResult(null)
  }

  useEffect(
    () => () => {
      if (intervalRef.current) clearInterval(intervalRef.current)
    },
    [],
  )

  const clearHistory = () => setHistory([])
  const deleteEntry = (id: string) => setHistory((prev) => prev.filter((entry) => entry.id !== id))

  return {
    duration,
    changeDuration,
    isRunning,
    timeLeft,
    clickCount,
    lastInterval,
    result,
    registerClick,
    history,
    clearHistory,
    deleteEntry,
  }
}
