import { Zap } from 'lucide-react'
import { PageHeader } from '../../components/shared/PageHeader'
import { HistoryPanel } from '../../components/shared/HistoryPanel'
import { TimerDisplay } from './TimerDisplay'
import { ConfigPopover } from './ConfigPopover'
import { useReactionTimer } from './useReactionTimer'

export function ReactionTimerPage() {
  const {
    inputMode,
    setInputMode,
    isConfigOpen,
    setIsConfigOpen,
    history,
    gameState,
    resultTime,
    handlePadClick,
    clearHistory,
    deleteEntry,
  } = useReactionTimer()

  return (
    <div className="flex flex-1 flex-col gap-5">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <PageHeader
          icon={Zap}
          title="Reaction Timer"
          description="Measure how fast you react to a visual cue."
          accent="timer"
        />
        <ConfigPopover
          inputMode={inputMode}
          onChange={setInputMode}
          open={isConfigOpen}
          onOpenChange={setIsConfigOpen}
        />
      </div>

      <div className="flex flex-1 flex-col gap-5 lg:flex-row">
        <TimerDisplay gameState={gameState} resultTime={resultTime} onTrigger={handlePadClick} />
        <div className="flex min-h-[360px] w-full lg:w-80 lg:shrink-0">
          <HistoryPanel
            history={history}
            onClear={clearHistory}
            onDelete={deleteEntry}
            formatValue={(v) => `${v} ms`}
            accent="timer"
            unitLabel="attempts"
          />
        </div>
      </div>
    </div>
  )
}
