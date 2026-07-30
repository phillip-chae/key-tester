import { MousePointerClick } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { PageHeader } from '../../components/shared/PageHeader'
import { HistoryPanel } from '../../components/shared/HistoryPanel'
import { GlassPanel } from '../../components/ui/card'
import { SegmentedControl } from '../../components/ui/segmented-control'
import { cn } from '../../lib/cn'
import { useClickTracking, type TestDuration } from './useClickTracking'

const durationOptions: { value: '5' | '10'; label: string }[] = [
  { value: '5', label: '5s' },
  { value: '10', label: '10s' },
]

export function ClickSpeedPage() {
  const {
    duration,
    changeDuration,
    isRunning,
    isCoolingDown,
    timeLeft,
    clickCount,
    lastInterval,
    result,
    registerClick,
    history,
    clearHistory,
    deleteEntry,
  } = useClickTracking()

  return (
    <div className="flex flex-1 flex-col gap-5">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <PageHeader
          icon={MousePointerClick}
          title="Click Speed"
          description="Clicks per second and double-click interval."
          accent="click"
        />
        <SegmentedControl
          layoutId="click-duration-pill"
          value={String(duration) as '5' | '10'}
          onChange={(value) => changeDuration(Number(value) as TestDuration)}
          options={durationOptions}
        />
      </div>

      <div className="flex flex-1 flex-col gap-5 lg:flex-row">
        <GlassPanel
          elevation="standard"
          onClick={registerClick}
          className={cn(
            'flex min-h-[320px] flex-1 select-none flex-col items-center justify-center gap-2 bg-tool-click/5 p-8 text-center transition-opacity duration-300',
            isCoolingDown ? 'cursor-default opacity-60' : 'cursor-pointer',
          )}
        >
          <AnimatePresence mode="wait">
            {result ? (
              <motion.div
                key="result"
                initial={{ opacity: 0, scale: 0.85 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0, scale: 0.85 }}
                transition={{ type: 'spring', stiffness: 400, damping: 25 }}
                className="flex flex-col items-center gap-2"
              >
                <div className="text-6xl font-bold tabular-nums text-tool-click">{result.cps}</div>
                <div className="text-sm font-medium uppercase tracking-wide text-ink-muted">clicks / second</div>
                <div className="mt-2 text-sm text-ink-muted">
                  {result.clicks} clicks in {duration}s
                  {isCoolingDown ? ' · cooling down…' : ' · click to try again'}
                </div>
              </motion.div>
            ) : isRunning ? (
              <motion.div
                key="running"
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                className="flex flex-col items-center gap-2"
              >
                <div className="text-7xl font-bold tabular-nums text-tool-click">{clickCount}</div>
                <div className="text-sm font-medium text-ink-muted">{timeLeft.toFixed(1)}s left</div>
                {lastInterval !== null && (
                  <div className="mt-2 text-xs text-ink-subtle">Last gap: {lastInterval} ms</div>
                )}
              </motion.div>
            ) : (
              <motion.div
                key="idle"
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                className="flex flex-col items-center gap-3"
              >
                <MousePointerClick size={48} className="text-tool-click" />
                <h2 className="text-xl font-semibold">Click as fast as you can</h2>
                <p className="text-sm text-ink-muted">First click starts a {duration}-second run.</p>
              </motion.div>
            )}
          </AnimatePresence>
        </GlassPanel>

        <div className="flex min-h-[360px] w-full lg:w-80 lg:shrink-0">
          <HistoryPanel
            history={history}
            onClear={clearHistory}
            onDelete={deleteEntry}
            formatValue={(v) => `${v} CPS`}
            accent="click"
            unitLabel="runs"
          />
        </div>
      </div>
    </div>
  )
}
