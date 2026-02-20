import React from 'react';
import type { GameState } from '../types';

interface TimerDisplayProps {
    gameState: GameState;
    resultTime: number | null;
    onTrigger: () => void;
}

export const TimerDisplay: React.FC<TimerDisplayProps> = ({ gameState, resultTime, onTrigger }) => {
    const getDisplayDetails = () => {
        switch (gameState) {
            case 'idle':
                return { bg: 'var(--state-idle)', text: 'Click or press configured key to start', icon: '⚡', textColor: 'var(--state-idle-text)' };
            case 'waiting':
                return { bg: 'var(--state-waiting)', text: 'Wait for green...', icon: '⏳', textColor: 'var(--state-waiting-text)' };
            case 'ready':
                return { bg: 'var(--state-ready)', text: 'CLICK NOW!', icon: '🟢', textColor: 'var(--state-ready-text)' };
            case 'result':
                return { bg: 'var(--panel-bg)', text: `${resultTime} ms`, icon: '⏱️', textColor: 'var(--text-color)' };
            case 'early':
                return { bg: 'var(--panel-bg)', text: 'Too early! Click to try again.', icon: '❌', textColor: 'var(--text-color)' };
        }
    };

    const details = getDisplayDetails();

    return (
        <div
            className="timer-area glass-panel"
            onClick={onTrigger}
            style={{
                flex: 1,
                width: '100%',
                display: 'flex',
                flexDirection: 'column',
                justifyContent: 'center',
                alignItems: 'center',
                background: details.bg,
                color: details.textColor,
                cursor: 'pointer',
                transition: 'background 0.2s ease, color 0.2s ease',
                userSelect: 'none'
            }}
        >
            <div style={{ fontSize: '64px', marginBottom: '20px' }}>{details.icon}</div>
            <h2 style={{ fontSize: '32px', fontWeight: 600, textAlign: 'center', padding: '0 20px' }}>
                {details.text}
            </h2>
            {gameState === 'result' && (
                <p style={{ marginTop: '20px', fontSize: '18px', color: 'var(--text-muted)' }}>Click to play again</p>
            )}
        </div>
    );
};
