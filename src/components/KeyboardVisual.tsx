import React from 'react'
import '../index.css'

interface KeyboardVisualProps {
    activeKeys: Set<string>;
}

export const KeyboardVisual: React.FC<KeyboardVisualProps> = ({ activeKeys }) => {
    // Ordered roughly like a physical keyboard.
    // Using KeyboardEvent.code values.
    const row0 = [
        { code: 'Escape', label: 'Esc', width: 1.2 }, { code: 'spacer_f1', width: 0.8, invisible: true },
        { code: 'F1', label: 'F1' }, { code: 'F2', label: 'F2' }, { code: 'F3', label: 'F3' }, { code: 'F4', label: 'F4' },
        { code: 'spacer_f2', width: 0.5, invisible: true },
        { code: 'F5', label: 'F5' }, { code: 'F6', label: 'F6' }, { code: 'F7', label: 'F7' }, { code: 'F8', label: 'F8' },
        { code: 'spacer_f3', width: 0.5, invisible: true },
        { code: 'F9', label: 'F9' }, { code: 'F10', label: 'F10' }, { code: 'F11', label: 'F11' }, { code: 'F12', label: 'F12' },
        { code: 'spacer_f4', width: 0.5, invisible: true },
        { code: 'PrintScreen', label: 'PrtSc' }, { code: 'ScrollLock', label: 'ScrLk' }, { code: 'Pause', label: 'Pause' }
    ];

    const spacerNav = { width: 0.5, invisible: true };

    const row1 = [
        { code: 'Backquote', label: '`' }, { code: 'Digit1', label: '1' }, { code: 'Digit2', label: '2' },
        { code: 'Digit3', label: '3' }, { code: 'Digit4', label: '4' }, { code: 'Digit5', label: '5' },
        { code: 'Digit6', label: '6' }, { code: 'Digit7', label: '7' }, { code: 'Digit8', label: '8' },
        { code: 'Digit9', label: '9' }, { code: 'Digit0', label: '0' }, { code: 'Minus', label: '-' },
        { code: 'Equal', label: '=' }, { code: 'Backspace', label: 'Backspace', width: 2 },
        { ...spacerNav, code: 'spacer_nav1' }, { code: 'Insert', label: 'Ins' }, { code: 'Home', label: 'Home' }, { code: 'PageUp', label: 'PgUp' }
    ];
    const row2 = [
        { code: 'Tab', label: 'Tab', width: 1.5 }, { code: 'KeyQ', label: 'Q' }, { code: 'KeyW', label: 'W' },
        { code: 'KeyE', label: 'E' }, { code: 'KeyR', label: 'R' }, { code: 'KeyT', label: 'T' },
        { code: 'KeyY', label: 'Y' }, { code: 'KeyU', label: 'U' }, { code: 'KeyI', label: 'I' },
        { code: 'KeyO', label: 'O' }, { code: 'KeyP', label: 'P' }, { code: 'BracketLeft', label: '[' },
        { code: 'BracketRight', label: ']' }, { code: 'Backslash', label: '\\', width: 1.5 },
        { ...spacerNav, code: 'spacer_nav2' }, { code: 'Delete', label: 'Del' }, { code: 'End', label: 'End' }, { code: 'PageDown', label: 'PgDn' }
    ];
    const row3 = [
        { code: 'CapsLock', label: 'Caps', width: 1.75 }, { code: 'KeyA', label: 'A' }, { code: 'KeyS', label: 'S' },
        { code: 'KeyD', label: 'D' }, { code: 'KeyF', label: 'F' }, { code: 'KeyG', label: 'G' },
        { code: 'KeyH', label: 'H' }, { code: 'KeyJ', label: 'J' }, { code: 'KeyK', label: 'K' },
        { code: 'KeyL', label: 'L' }, { code: 'Semicolon', label: ';' }, { code: 'Quote', label: '\'' },
        { code: 'Enter', label: 'Enter', width: 2.25 },
        { code: 'spacer_nav3', width: 3.5, invisible: true }
    ];
    const row4 = [
        { code: 'ShiftLeft', label: 'Shift', width: 2.25 }, { code: 'KeyZ', label: 'Z' }, { code: 'KeyX', label: 'X' },
        { code: 'KeyC', label: 'C' }, { code: 'KeyV', label: 'V' }, { code: 'KeyB', label: 'B' },
        { code: 'KeyN', label: 'N' }, { code: 'KeyM', label: 'M' }, { code: 'Comma', label: ',' },
        { code: 'Period', label: '.' }, { code: 'Slash', label: '/' }, { code: 'ShiftRight', label: 'Shift', width: 2.75 },
        { code: 'spacer_nav4', width: 1.5, invisible: true }, { code: 'ArrowUp', label: '↑' }, { code: 'spacer_nav5', width: 1, invisible: true }
    ];
    const row5 = [
        { code: 'ControlLeft', label: 'Ctrl', width: 1.25 }, { code: 'MetaLeft', label: 'Win', width: 1.25 },
        { code: 'AltLeft', label: 'Alt', width: 1.25 }, { code: 'Space', label: 'Space', width: 6.25 },
        { code: 'AltRight', label: 'Alt', width: 1.25 }, { code: 'MetaRight', label: 'Win', width: 1.25 },
        { code: 'ContextMenu', label: 'Menu', width: 1.25 }, { code: 'ControlRight', label: 'Ctrl', width: 1.25 },
        { ...spacerNav, code: 'spacer_nav6' }, { code: 'ArrowLeft', label: '←' }, { code: 'ArrowDown', label: '↓' }, { code: 'ArrowRight', label: '→' }
    ];

    const rows = [row0, row1, row2, row3, row4, row5];

    return (
        <div style={{ maxWidth: '100%', overflowX: 'auto', paddingBottom: '16px' }}>
            <div className="keyboard-visual" style={{
                display: 'flex',
                flexDirection: 'column',
                gap: '8px',
                padding: '24px',
                borderRadius: '24px',
                background: 'var(--panel-bg)',
                backdropFilter: 'blur(40px) saturate(180%)',
                WebkitBackdropFilter: 'blur(40px) saturate(180%)',
                boxShadow: 'var(--panel-shadow)',
                width: 'max-content',
                margin: '0 auto'
            }}>
                {rows.map((row, rowIndex) => (
                    <div key={rowIndex} style={{ display: 'flex', gap: '8px', justifyContent: 'center' }}>
                        {row.map((key) => {
                            if ((key as any).invisible) {
                                return <div key={key.code} style={{ width: `${(key.width || 1) * 56}px`, minWidth: `${(key.width || 1) * 56}px` }} />
                            }
                            const isActive = activeKeys.has(key.code);
                            return (
                                <div
                                    key={key.code}
                                    className={`keyboard-key glass-panel ${isActive ? 'active' : ''}`}
                                    style={{
                                        display: 'flex',
                                        justifyContent: 'center',
                                        alignItems: 'center',
                                        height: '56px',
                                        width: `${(key.width || 1) * 56}px`,
                                        minWidth: `${(key.width || 1) * 56}px`,
                                        borderRadius: '12px',
                                        fontSize: '14px',
                                        fontWeight: 600,
                                        transition: 'background 0.1s ease, transform 0.1s ease, box-shadow 0.1s ease',
                                        userSelect: 'none',
                                        /* Overriding base glass-panel properties for keys */
                                        boxShadow: isActive ? 'var(--key-active-shadow)' : '0 2px 5px rgba(0,0,0,0.1), inset 0 1px 1px rgba(255, 255, 255, 0.4)',
                                        background: isActive ? 'var(--state-ready)' : 'var(--button-bg)',
                                        transform: isActive ? 'translateY(2px)' : 'translateY(0)',
                                        color: isActive ? 'var(--state-ready-text)' : 'var(--text-color)'
                                    }}
                                >
                                    {key.label}
                                </div>
                            )
                        })}
                    </div>
                ))}
            </div>
        </div>
    )
}
