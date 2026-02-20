import React, { useState, useEffect } from 'react'
import { KeyboardVisual } from '../components/KeyboardVisual'

export const KeyboardTestPage: React.FC = () => {
    const [activeKeys, setActiveKeys] = useState<Set<string>>(new Set())

    useEffect(() => {
        const handleKeyDown = (e: KeyboardEvent) => {
            e.preventDefault(); // Prevent scrolling on space/arrows when testing keys
            setActiveKeys(prev => {
                const next = new Set(prev)
                next.add(e.code)
                return next
            })
        }

        const handleKeyUp = (e: KeyboardEvent) => {
            e.preventDefault();
            setActiveKeys(prev => {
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

    return (
        <div style={{ display: 'flex', flexDirection: 'column', flex: 1, gap: '30px', alignItems: 'center', padding: '20px 0' }}>

            <div
                className="glass-panel"
                style={{
                    padding: '20px 40px',
                    textAlign: 'center',
                    display: 'inline-block'
                }}
            >
                <h2 style={{ fontSize: '28px', marginBottom: '10px' }}>Keyboard Integrity Tester</h2>
                <p style={{ color: 'var(--text-muted)' }}>Press any keys on your keyboard to verify that they are functioning correctly.</p>

                <div style={{ marginTop: '20px', fontSize: '18px' }}>
                    <strong>Keys pressed: </strong>
                    <span style={{ color: 'var(--state-ready-text)', fontWeight: 'bold' }}>
                        {activeKeys.size === 0 ? 'None' : Array.from(activeKeys).join(' + ')}
                    </span>
                </div>
            </div>

            <div style={{ width: '100%', display: 'flex', justifyContent: 'center' }}>
                <KeyboardVisual activeKeys={activeKeys} />
            </div>

        </div>
    )
}
