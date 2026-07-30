import { motion } from 'motion/react'
import { cn } from '../../lib/cn'

interface KeyDef {
  code: string
  label?: string
  width?: number
  invisible?: boolean
}

const spacerNav: Omit<KeyDef, 'code'> = { width: 0.5, invisible: true }

// Roughly laid out like a physical Tenkeyless (TKL) board, using KeyboardEvent.code values.
const row0: KeyDef[] = [
  { code: 'Escape', label: 'Esc', width: 1.2 },
  { code: 'spacer_f1', width: 0.8, invisible: true },
  { code: 'F1', label: 'F1' }, { code: 'F2', label: 'F2' }, { code: 'F3', label: 'F3' }, { code: 'F4', label: 'F4' },
  { code: 'spacer_f2', width: 0.5, invisible: true },
  { code: 'F5', label: 'F5' }, { code: 'F6', label: 'F6' }, { code: 'F7', label: 'F7' }, { code: 'F8', label: 'F8' },
  { code: 'spacer_f3', width: 0.5, invisible: true },
  { code: 'F9', label: 'F9' }, { code: 'F10', label: 'F10' }, { code: 'F11', label: 'F11' }, { code: 'F12', label: 'F12' },
  { code: 'spacer_f4', width: 0.5, invisible: true },
  { code: 'PrintScreen', label: 'PrtSc' }, { code: 'ScrollLock', label: 'ScrLk' }, { code: 'Pause', label: 'Pause' },
]

const row1: KeyDef[] = [
  { code: 'Backquote', label: '`' }, { code: 'Digit1', label: '1' }, { code: 'Digit2', label: '2' },
  { code: 'Digit3', label: '3' }, { code: 'Digit4', label: '4' }, { code: 'Digit5', label: '5' },
  { code: 'Digit6', label: '6' }, { code: 'Digit7', label: '7' }, { code: 'Digit8', label: '8' },
  { code: 'Digit9', label: '9' }, { code: 'Digit0', label: '0' }, { code: 'Minus', label: '-' },
  { code: 'Equal', label: '=' }, { code: 'Backspace', label: 'Backspace', width: 2 },
  { ...spacerNav, code: 'spacer_nav1' }, { code: 'Insert', label: 'Ins' }, { code: 'Home', label: 'Home' }, { code: 'PageUp', label: 'PgUp' },
]

const row2: KeyDef[] = [
  { code: 'Tab', label: 'Tab', width: 1.5 }, { code: 'KeyQ', label: 'Q' }, { code: 'KeyW', label: 'W' },
  { code: 'KeyE', label: 'E' }, { code: 'KeyR', label: 'R' }, { code: 'KeyT', label: 'T' },
  { code: 'KeyY', label: 'Y' }, { code: 'KeyU', label: 'U' }, { code: 'KeyI', label: 'I' },
  { code: 'KeyO', label: 'O' }, { code: 'KeyP', label: 'P' }, { code: 'BracketLeft', label: '[' },
  { code: 'BracketRight', label: ']' }, { code: 'Backslash', label: '\\', width: 1.5 },
  { ...spacerNav, code: 'spacer_nav2' }, { code: 'Delete', label: 'Del' }, { code: 'End', label: 'End' }, { code: 'PageDown', label: 'PgDn' },
]

const row3: KeyDef[] = [
  { code: 'CapsLock', label: 'Caps', width: 1.75 }, { code: 'KeyA', label: 'A' }, { code: 'KeyS', label: 'S' },
  { code: 'KeyD', label: 'D' }, { code: 'KeyF', label: 'F' }, { code: 'KeyG', label: 'G' },
  { code: 'KeyH', label: 'H' }, { code: 'KeyJ', label: 'J' }, { code: 'KeyK', label: 'K' },
  { code: 'KeyL', label: 'L' }, { code: 'Semicolon', label: ';' }, { code: 'Quote', label: "'" },
  { code: 'Enter', label: 'Enter', width: 2.25 },
  { code: 'spacer_nav3', width: 3.5, invisible: true },
]

const row4: KeyDef[] = [
  { code: 'ShiftLeft', label: 'Shift', width: 2.25 }, { code: 'KeyZ', label: 'Z' }, { code: 'KeyX', label: 'X' },
  { code: 'KeyC', label: 'C' }, { code: 'KeyV', label: 'V' }, { code: 'KeyB', label: 'B' },
  { code: 'KeyN', label: 'N' }, { code: 'KeyM', label: 'M' }, { code: 'Comma', label: ',' },
  { code: 'Period', label: '.' }, { code: 'Slash', label: '/' }, { code: 'ShiftRight', label: 'Shift', width: 2.75 },
  { code: 'spacer_nav4', width: 1.5, invisible: true }, { code: 'ArrowUp', label: '↑' }, { code: 'spacer_nav5', width: 1, invisible: true },
]

const row5: KeyDef[] = [
  { code: 'ControlLeft', label: 'Ctrl', width: 1.25 }, { code: 'MetaLeft', label: 'Win', width: 1.25 },
  { code: 'AltLeft', label: 'Alt', width: 1.25 }, { code: 'Space', label: 'Space', width: 6.25 },
  { code: 'AltRight', label: 'Alt', width: 1.25 }, { code: 'MetaRight', label: 'Win', width: 1.25 },
  { code: 'ContextMenu', label: 'Menu', width: 1.25 }, { code: 'ControlRight', label: 'Ctrl', width: 1.25 },
  { ...spacerNav, code: 'spacer_nav6' }, { code: 'ArrowLeft', label: '←' }, { code: 'ArrowDown', label: '↓' }, { code: 'ArrowRight', label: '→' },
]

const rows = [row0, row1, row2, row3, row4, row5]

interface KeyboardVisualProps {
  activeKeys: Set<string>
  testedKeys: Set<string>
}

export function KeyboardVisual({ activeKeys, testedKeys }: KeyboardVisualProps) {
  return (
    <div className="w-full overflow-x-auto pb-4">
      {/* min/max width let the layout scale fluidly with the window instead of staying
          a fixed size — every row's key widths sum to the same 18.5 units by design,
          so `fr` columns keep keys aligned across rows at any container width. */}
      <div className="glass mx-auto flex w-full min-w-[720px] max-w-[1100px] flex-col gap-2 p-6">
        {rows.map((row, rowIndex) => (
          <div
            key={rowIndex}
            className="grid gap-2"
            style={{ gridTemplateColumns: row.map((key) => `${key.width ?? 1}fr`).join(' ') }}
          >
            {row.map((key) => {
              const aspectRatio = key.width ?? 1

              if (key.invisible) {
                return <div key={key.code} style={{ aspectRatio }} />
              }

              const isActive = activeKeys.has(key.code)
              const wasTested = testedKeys.has(key.code)

              return (
                <motion.div
                  key={key.code}
                  style={{ aspectRatio }}
                  animate={{ y: isActive ? 2 : 0, scale: isActive ? 0.96 : 1 }}
                  transition={{ type: 'spring', stiffness: 500, damping: 30 }}
                  className={cn(
                    'flex select-none items-center justify-center rounded-xl text-[13px] font-semibold transition-colors duration-150',
                    isActive
                      ? 'bg-tool-keyboard text-white shadow-[0_2px_14px_rgba(52,199,89,0.35)] ring-2 ring-tool-keyboard'
                      : wasTested
                        ? 'bg-tool-keyboard/10 text-tool-keyboard ring-1 ring-tool-keyboard/25'
                        : 'bg-ink/[0.035] text-ink-muted ring-1 ring-ink/[0.05]',
                  )}
                >
                  {key.label}
                </motion.div>
              )
            })}
          </div>
        ))}
      </div>
    </div>
  )
}
