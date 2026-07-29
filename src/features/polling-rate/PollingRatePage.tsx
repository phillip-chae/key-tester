import { Activity } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { PageHeader } from '../../components/shared/PageHeader'
import { HistoryPanel } from '../../components/shared/HistoryPanel'
import { GlassPanel } from '../../components/ui/card'
import { Button } from '../../components/ui/button'
import { Badge } from '../../components/ui/badge'
import { TEST_DURATION_MS, usePollingRate } from './usePollingRate'

export function PollingRatePage() {
  const { isRunning, timeLeft, liveHz, result, startTest, handleMouseMove, history, clearHistory, deleteEntry } =
    usePollingRate()

  return (
    <div className="flex flex-1 flex-col gap-5">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <PageHeader
          icon={Activity}
          title="Polling Rate"
          description="Estimate your mouse's report rate in Hz."
          accent="polling"
        />
        <Badge tone="accent" className="text-tool-polling">
          Estimate
        </Badge>
      </div>

      <div className="flex flex-1 flex-col gap-5 lg:flex-row">
        <GlassPanel
          elevation="standard"
          onMouseMove={handleMouseMove}
          className="flex min-h-[320px] flex-1 select-none flex-col items-center justify-center gap-3 bg-tool-polling/5 p-8 text-center"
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
                {result.sampleCount < 5 ? (
                  <>
                    <div className="text-xl font-semibold">Not enough movement</div>
                    <p className="max-w-xs text-sm text-ink-muted">
                      Keep the mouse moving inside this panel for the full 3 seconds, then try again.
                    </p>
                  </>
                ) : (
                  <>
                    <div className="text-6xl font-bold tabular-nums text-tool-polling">{result.avgHz}</div>
                    <div className="text-sm font-medium uppercase tracking-wide text-ink-muted">hz (average)</div>
                    <div className="mt-2 text-sm text-ink-muted">Peak {result.maxHz} Hz · {result.sampleCount} samples</div>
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
                className="flex flex-col items-center gap-2"
              >
                <div className="text-6xl font-bold tabular-nums text-tool-polling">{liveHz ?? '—'}</div>
                <div className="text-sm font-medium uppercase tracking-wide text-ink-muted">hz</div>
                <div className="mt-2 text-sm text-ink-muted">
                  Keep moving · {(timeLeft / 1000).toFixed(1)}s left
                </div>
              </motion.div>
            ) : (
              <motion.div
                key="idle"
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                className="flex flex-col items-center gap-3"
              >
                <Activity size={48} className="text-tool-polling" />
                <h2 className="text-xl font-semibold">Mouse polling rate</h2>
                <p className="max-w-xs text-sm text-ink-muted">
                  Start the test, then move your mouse around inside this panel for {TEST_DURATION_MS / 1000} seconds.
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
            accent="polling"
            unitLabel="runs"
          />
        </div>
      </div>

      <p className="text-xs text-ink-subtle">
        Browsers throttle and coalesce mouse-move events, so this reads as an estimate — it can undercount a
        high-polling-rate gaming mouse (500&nbsp;Hz+), but is consistent enough to compare before/after changes.
      </p>
    </div>
  )
}
