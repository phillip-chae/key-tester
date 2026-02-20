import React, { useState, useEffect, useRef } from 'react'
import { v4 as uuidv4 } from 'uuid'
import { TimerDisplay } from '../components/TimerDisplay'
import { HistorySidebar } from '../components/HistorySidebar'
import { ConfigModal } from '../components/ConfigModal'

export type GameState = 'idle' | 'waiting' | 'ready' | 'result' | 'early'
export type InputMode = 'mouse' | 'Space' | 'any'

export interface HistoryEntry {
    id: string
    timeMs: number
    date: number
}

// Removed unused global variables

export const ReactionTimerPage: React.FC = () => {
    // Configuration
    const [inputMode, setInputMode] = useState<InputMode>('mouse')
    const [isConfigOpen, setIsConfigOpen] = useState(false)

    // History state
    const [history, setHistory] = useState<HistoryEntry[]>(() => {
        const saved = localStorage.getItem('reactionHistory')
        if (saved) {
            try {
                return JSON.parse(saved)
            } catch (e) {
                return []
            }
        }
        return []
    })

    // Game state
    const [gameState, setGameState] = useState<GameState>('idle')
    const [resultTime, setResultTime] = useState<number>(0)

    // Refs for timer logic
    const timeoutRef = useRef<number | null>(null)
    const startTimeRef = useRef<number>(0)

    // Sync state to global variables for event listeners

    // Save history to local storage
    useEffect(() => {
        localStorage.setItem('reactionHistory', JSON.stringify(history))
    }, [history])

    const startGame = () => {
        if (gameState === 'waiting' || gameState === 'ready') return

        setGameState('waiting')
        setResultTime(0)

        // Clear any existing timeouts
        if (timeoutRef.current) clearTimeout(timeoutRef.current)

        // Random delay between 2 and 5 seconds
        const delay = Math.random() * 3000 + 2000

        timeoutRef.current = window.setTimeout(() => {
            setGameState('ready')
            startTimeRef.current = performance.now()
        }, delay)
    }

    const handleTrigger = () => {
        if (gameState === 'idle' || gameState === 'result' || gameState === 'early') {
            // Start a new game
            startGame()
        } else if (gameState === 'waiting') {
            // Clicked too early
            if (timeoutRef.current) clearTimeout(timeoutRef.current)
            setGameState('early')
        } else if (gameState === 'ready') {
            // Successful reaction
            const endTime = performance.now()
            const reactionTime = Math.round(endTime - startTimeRef.current)
            setResultTime(reactionTime)
            setGameState('result')

            const newEntry: HistoryEntry = {
                id: uuidv4(),
                timeMs: reactionTime,
                date: Date.now()
            }
            setHistory(prev => [...prev, newEntry])
        }
    }

    // Handle Keyboard / Global events based on inputMode
    useEffect(() => {
        const handleKeyDown = (e: KeyboardEvent) => {
            // Ignore if config is open
            if (isConfigOpen) return;

            // DO NOT trigger 'start' or 'restart' events via key press (only mouse clicks should start)
            if (gameState === 'idle' || gameState === 'result' || gameState === 'early') {
                return;
            }

            if (inputMode === 'Space' && e.code === 'Space') {
                e.preventDefault() // prevent page scroll
                handleTrigger()
            } else if (inputMode === 'any') {
                e.preventDefault() // prevent default actions if they use keys to play
                handleTrigger()
            }
        }

        const handleGlobalMouseDown = () => {
            if (isConfigOpen) return;

            // If clicking inside the history area or config modal, don't trigger game events
            // We can do this by checking if the target is inside our main timer area or just ignore
            // But actually, we only want to click the main timer area to play.
            // So let's rely on the onClick attached specifically to the TimerDisplay instead,
            // UNLESS the mode is 'any', then any click anywhere might trigger it?
            // Actually, better UX: 'mouse' mode means clicking the TimerDisplay.
            // Let's handle 'mouse' and 'any' clicks via the TimerDisplay's onClick only to avoid 
            // weird bugs when clicking history or config buttons.
        }

        window.addEventListener('keydown', handleKeyDown)
        window.addEventListener('mousedown', handleGlobalMouseDown)

        return () => {
            window.removeEventListener('keydown', handleKeyDown)
            window.removeEventListener('mousedown', handleGlobalMouseDown)
        }
    }, [gameState, inputMode, isConfigOpen]) // Re-bind when state changes so handleTrigger gets latest state!

    return (
        <>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '20px', zIndex: 10, flexShrink: 0, width: '100%' }}>
                <div>
                    <span style={{ fontSize: '14px', color: 'var(--text-muted)' }}>Mode: {inputMode}</span>
                </div>
                <button className="glass-button" onClick={() => setIsConfigOpen(true)}>
                    Config
                </button>
            </div>

            <main style={{ display: 'flex', flexWrap: 'wrap', flex: 1, gap: '20px', zIndex: 1, minHeight: 0, width: '100%' }}>
                <div style={{ flex: '1 1 500px', display: 'flex', minHeight: '300px' }}>
                    <TimerDisplay
                        gameState={gameState}
                        resultTime={resultTime}
                        onTrigger={() => {
                            if (inputMode === 'mouse' || inputMode === 'any') {
                                handleTrigger();
                            } else if (inputMode === 'Space' && (gameState === 'idle' || gameState === 'result' || gameState === 'early')) {
                                // Allow mouse to start/restart even in space mode
                                handleTrigger();
                            }
                        }}
                    />
                </div>

                <div style={{ flex: '0 1 350px', display: 'flex', minHeight: '400px', minWidth: '300px', maxHeight: 'calc(100vh - 120px)' }}>
                    <HistorySidebar
                        history={history}
                        onClearAll={() => setHistory([])}
                        onDeleteEntry={(id) => setHistory(prev => prev.filter(e => e.id !== id))}
                    />
                </div>
            </main>

            <ConfigModal
                isOpen={isConfigOpen}
                currentMode={inputMode as any}
                onClose={() => setIsConfigOpen(false)}
                onSelectMode={(mode) => setInputMode(mode as any)}
            />
        </>
    )
}
