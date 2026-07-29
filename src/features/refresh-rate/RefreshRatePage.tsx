import { Monitor } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { PageHeader } from '../../components/shared/PageHeader'
import { HistoryPanel } from '../../components/shared/HistoryPanel'
import { GlassPanel } from '../../components/ui/card'
import { Button } from '../../components/ui/button'
import { Badge } from '../../components/ui/badge'
import { useRefreshRate } from './useRefreshRate'

export function RefreshRatePage() {
  const { isRunning, progress, result, startTest, history, clearHistory, deleteEntry } = useRefreshRate()

  return (
    <div className="flex flex-1 flex-col gap-5">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <PageHeader
          icon={Monitor}
          title="Refresh Rate"
          description="Estimate your display's refresh rate in Hz."
          accent="refresh"
        />
        <Badge tone="accent" className="text-tool-refresh">
          Estimate
        </Badge>
      </div>

      <div className="flex flex-1 flex-col gap-5 lg:flex-row">
        <GlassPanel
          elevation="standard"
          className="flex min-h-[320px] flex-1 select-none flex-col items-center justify-center gap-3 bg-tool-refresh/5 p-8 text-center"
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
                {result.frameCount < 10 ? (
                  <div className="text-xl font-semibold">Couldn&apos;t get a clean reading — try again</div>
                ) : (
                  <>
                    <div className="text-6xl font-bold tabular-nums text-tool-refresh">{result.snappedHz}</div>
                    <div className="text-sm font-medium uppercase tracking-wide text-ink-muted">hz</div>
                    <div className="mt-2 text-sm text-ink-muted">Raw measurement: {result.rawHz} Hz</div>
                  </>
                )}
                <Button variant="secondary" size="sm" className="mt-3" onClick={startTest}>
                  Test again
                </Button>
              </motion.div>
            ) : isRunning ? (
              <motion.div
                key="running"
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                className="flex w-full max-w-xs flex-col items-center gap-4"
              >
                <div className="text-lg font-semibold text-tool-refresh">Measuring…</div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-ink/[0.08]">
                  <motion.div
                    className="h-full rounded-full bg-tool-refresh"
                    style={{ width: `${progress * 100}%` }}
                  />
                </div>
              </motion.div>
            ) : (
              <motion.div
                key="idle"
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                className="flex flex-col items-center gap-3"
              >
                <Monitor size={48} className="text-tool-refresh" />
                <h2 className="text-xl font-semibold">Display refresh rate</h2>
                <p className="max-w-xs text-sm text-ink-muted">
                  Samples animation frame timing for 2 seconds to estimate your monitor's Hz.
                </p>
                <Button onClick={startTest} className="mt-1">
                  Start test
                </Button>
              </motion.div>
            )}
          </AnimatePresence>
        </GlassPanel>

        <div className="flex min-h-[360px] w-full lg:w-80 lg:shrink-0">
          <HistoryPanel
            history={history}
            onClear={clearHistory}
            onDelete={deleteEntry}
            formatValue={(v) => `${v} Hz`}
            accent="refresh"
            unitLabel="runs"
          />
        </div>
      </div>

      <p className="text-xs text-ink-subtle">
        Based on animation-frame timing, snapped to the nearest common refresh rate. Background tabs, GPU
        throttling, or a busy system can skew a single reading — run it a few times if the number looks off.
      </p>
    </div>
  )
}
