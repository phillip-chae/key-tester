import { AnimatePresence, motion } from 'motion/react'
import { Hourglass, Play, Timer, XCircle, Zap } from 'lucide-react'
import type { ComponentType } from 'react'
import type { GameState } from './useReactionTimer'
import { GlassPanel } from '../../components/ui/card'
import { cn } from '../../lib/cn'

interface TimerDisplayProps {
  gameState: GameState
  resultTime: number
  onTrigger: () => void
}

const stateConfig: Record<GameState, { icon: ComponentType<{ size?: number; className?: string }>; label: string; className: string }> = {
  idle: { icon: Play, label: 'Click or press your trigger key to start', className: 'bg-tool-timer/10 text-tool-timer' },
  waiting: { icon: Hourglass, label: 'Wait for green…', className: 'bg-danger/10 text-danger' },
  ready: { icon: Zap, label: 'Click now!', className: 'bg-success/10 text-success' },
  result: { icon: Timer, label: '', className: 'text-ink' },
  early: { icon: XCircle, label: 'Too early — click to try again', className: 'text-ink' },
}

export function TimerDisplay({ gameState, resultTime, onTrigger }: TimerDisplayProps) {
  const config = stateConfig[gameState]
  const Icon = config.icon

  return (
    <GlassPanel
      elevation="standard"
      onClick={onTrigger}
      className={cn(
        'flex min-h-[320px] flex-1 cursor-pointer select-none flex-col items-center justify-center gap-5 p-8 transition-colors duration-300',
        config.className,
      )}
    >
      <AnimatePresence mode="wait">
        <motion.div
          key={gameState}
          initial={{ opacity: 0, scale: 0.85 }}
          animate={{ opacity: 1, scale: 1 }}
          exit={{ opacity: 0, scale: 0.85 }}
          transition={{ type: 'spring', stiffness: 400, damping: 25 }}
          className="flex flex-col items-center gap-5"
        >
          {gameState === 'result' ? (
            <>
              <Icon size={56} />
              <div className="text-center">
                <div className="text-5xl font-bold tabular-nums">{resultTime} ms</div>
                <p className="mt-3 text-sm text-ink-muted">Click to play again</p>
              </div>
            </>
          ) : (
            <>
              <Icon size={56} className={gameState === 'ready' ? 'animate-pulse' : undefined} />
              <h2 className="max-w-xs text-center text-xl font-semibold">{config.label}</h2>
            </>
          )}
        </motion.div>
      </AnimatePresence>
    </GlassPanel>
  )
}
