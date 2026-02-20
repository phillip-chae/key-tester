import { useState, useEffect } from 'react'
import { ReactionTimerPage } from './pages/ReactionTimerPage'
import { KeyboardTestPage } from './pages/KeyboardTestPage'

export type PageView = 'timer' | 'keyboard'

function App() {
  const [activePage, setActivePage] = useState<PageView>('timer')

  // Theme state
  const [isDarkMode, setIsDarkMode] = useState(() => {
    if (typeof window !== 'undefined' && window.matchMedia) {
      return window.matchMedia('(prefers-color-scheme: dark)').matches
    }
    return false
  })

  // Apply theme to document
  useEffect(() => {
    document.documentElement.setAttribute('data-theme', isDarkMode ? 'dark' : 'light')
  }, [isDarkMode])

  return (
    <div className="app-container" style={{ width: '100%', minHeight: '100vh', display: 'flex', flexDirection: 'column', padding: '20px', gap: '20px' }}>

      {/* Root Navigation Header */}
      <header className="glass-panel" style={{ padding: '20px', display: 'flex', justifyContent: 'space-between', alignItems: 'center', zIndex: 10, flexShrink: 0 }}>
        <div style={{ display: 'flex', gap: '20px', alignItems: 'center' }}>
          <h1 style={{ fontSize: '24px', fontWeight: 600 }}>Tools</h1>

          {/* Navigation Controls */}
          <div style={{ display: 'flex', gap: '10px', background: 'var(--panel-bg)', padding: '5px', borderRadius: '16px', border: '1px solid var(--panel-border)', overflowX: 'auto' }}>
            <button
              className="glass-button"
              style={{
                background: activePage === 'timer' ? 'var(--text-color)' : 'transparent',
                color: activePage === 'timer' ? 'var(--bg-color)' : 'var(--text-color)',
                border: 'none',
                boxShadow: activePage === 'timer' ? 'var(--button-shadow)' : 'none',
                whiteSpace: 'nowrap'
              }}
              onClick={() => setActivePage('timer')}
            >
              Reaction Timer
            </button>
            <button
              className="glass-button"
              style={{
                background: activePage === 'keyboard' ? 'var(--text-color)' : 'transparent',
                color: activePage === 'keyboard' ? 'var(--bg-color)' : 'var(--text-color)',
                border: 'none',
                boxShadow: activePage === 'keyboard' ? 'var(--button-shadow)' : 'none',
                whiteSpace: 'nowrap'
              }}
              onClick={() => setActivePage('keyboard')}
            >
              Keyboard Tester
            </button>
          </div>
        </div>

        {/* Global Controls */}
        <div style={{ display: 'flex', gap: '10px' }}>
          <button
            className="glass-button"
            onClick={() => setIsDarkMode(!isDarkMode)}
            title="Toggle Theme"
            style={{ fontSize: '18px', padding: '10px 15px' }}
          >
            {isDarkMode ? '☀️' : '🌙'}
          </button>
        </div>
      </header>

      {/* Page Content */}
      <div style={{ display: 'flex', flexDirection: 'column', flex: 1, width: '100%' }}>
        {activePage === 'timer' && <ReactionTimerPage />}
        {activePage === 'keyboard' && <KeyboardTestPage />}
      </div>

    </div>
  )
}

export default App
