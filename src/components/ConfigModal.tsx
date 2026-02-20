import React from 'react';
import type { InputMode } from '../types';

interface ConfigModalProps {
    isOpen: boolean;
    currentMode: InputMode;
    onClose: () => void;
    onSelectMode: (mode: InputMode) => void;
}

export const ConfigModal: React.FC<ConfigModalProps> = ({ isOpen, currentMode, onClose, onSelectMode }) => {
    if (!isOpen) return null;

    return (
        <div style={{
            position: 'fixed',
            top: 0, left: 0, width: '100vw', height: '100vh',
            backgroundColor: 'rgba(0, 0, 0, 0.4)',
            backdropFilter: 'blur(4px)',
            display: 'flex',
            justifyContent: 'center',
            alignItems: 'center',
            zIndex: 1000
        }} onClick={onClose}>
            <div
                className="glass-panel"
                style={{ padding: '30px', width: '350px', display: 'flex', flexDirection: 'column', gap: '20px' }}
                onClick={(e) => e.stopPropagation()}
            >
                <h2 style={{ fontSize: '24px', fontWeight: 600, borderBottom: '1px solid rgba(255,255,255,0.2)', paddingBottom: '10px' }}>
                    Configuration
                </h2>

                <div>
                    <p style={{ marginBottom: '10px', opacity: 0.8 }}>Select trigger input:</p>
                    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
                        <button
                            className="glass-button"
                            style={{ background: currentMode === 'mouse' ? 'rgba(255,255,255,0.3)' : undefined }}
                            onClick={() => onSelectMode('mouse')}
                        >
                            Mouse Click Only
                        </button>
                        <button
                            className="glass-button"
                            style={{ background: currentMode === 'Space' ? 'rgba(255,255,255,0.3)' : undefined }}
                            onClick={() => onSelectMode('Space')}
                        >
                            Spacebar Only
                        </button>
                        <button
                            className="glass-button"
                            style={{ background: currentMode === 'Any' ? 'rgba(255,255,255,0.3)' : undefined }}
                            onClick={() => onSelectMode('Any')}
                        >
                            Any Key or Click
                        </button>
                    </div>
                </div>

                <button className="glass-button" style={{ marginTop: '10px', background: 'var(--state-ready)' }} onClick={onClose}>
                    Done
                </button>
            </div>
        </div>
    );
};
