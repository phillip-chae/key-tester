import React from 'react';
import type { HistoryEntry } from '../types';

interface HistorySidebarProps {
    history: HistoryEntry[];
    onClearAll: () => void;
    onDeleteEntry: (id: string) => void;
}

export const HistorySidebar: React.FC<HistorySidebarProps> = ({ history, onClearAll, onDeleteEntry }) => {
    // Sort by date newest first
    const sortedHistory = [...history].sort((a, b) => b.date - a.date);

    return (
        <aside className="history-area glass-panel" style={{ flex: 1, width: '100%', padding: '20px', display: 'flex', flexDirection: 'column' }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '15px', flexShrink: 0 }}>
                <h3 style={{ fontSize: '20px', fontWeight: 600 }}>History</h3>
                <span style={{ fontSize: '13px', color: 'var(--text-muted)' }}>{history.length} attempts</span>
            </div>

            <div className="custom-scrollbar" style={{ flex: 1, overflowY: 'auto', display: 'flex', flexDirection: 'column', gap: '10px', paddingRight: '8px', minHeight: 0 }}>
                {sortedHistory.length === 0 ? (
                    <p style={{ color: 'var(--text-muted)', textAlign: 'center', marginTop: '40px', fontSize: '14px' }}>No recorded times yet.</p>
                ) : (
                    sortedHistory.map((entry) => (
                        <div key={entry.id} style={{
                            display: 'flex',
                            justifyContent: 'space-between',
                            alignItems: 'center',
                            padding: '12px 15px',
                            background: 'var(--button-bg)',
                            borderRadius: '8px',
                            flexShrink: 0
                        }}>
                            <div>
                                <div style={{ fontSize: '16px', fontWeight: '600' }}>{entry.timeMs} ms</div>
                                <div style={{ fontSize: '12px', color: 'var(--text-muted)' }}>{new Date(entry.date).toLocaleTimeString()}</div>
                            </div>
                            <button
                                onClick={(e) => { e.stopPropagation(); onDeleteEntry(entry.id); }}
                                style={{
                                    background: 'transparent',
                                    border: 'none',
                                    color: 'var(--text-muted)',
                                    cursor: 'pointer',
                                    fontSize: '16px',
                                    padding: '5px'
                                }}
                                title="Delete entry"
                            >
                                ✕
                            </button>
                        </div>
                    ))
                )}
            </div>

            <button
                className="glass-button"
                style={{ marginTop: '15px', background: 'var(--state-waiting)', color: 'var(--state-waiting-text)', flexShrink: 0 }}
                onClick={onClearAll}
                disabled={history.length === 0}
            >
                Clear History
            </button>
        </aside>
    );
};
