import { Keyboard, RotateCcw } from 'lucide-react'
import { PageHeader } from '../../components/shared/PageHeader'
import { Button } from '../../components/ui/button'
import { KeyboardVisual } from './KeyboardVisual'
import { useKeyTracking } from './useKeyTracking'

export function KeyboardTesterPage() {
  const { activeKeys, testedKeys, resetTested } = useKeyTracking()

  return (
    <div className="flex flex-1 flex-col gap-6">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <PageHeader
          icon={Keyboard}
          title="Keyboard Tester"
          description="Press any key to confirm it registers correctly."
          accent="keyboard"
        />
        <Button variant="secondary" onClick={resetTested} disabled={testedKeys.size === 0}>
          <RotateCcw size={15} />
          Reset
        </Button>
      </div>

      <div className="glass-subtle flex flex-wrap items-center gap-x-6 gap-y-2 px-5 py-4 text-sm">
        <Legend swatchClass="bg-tool-keyboard" label="Currently held" />
        <Legend swatchClass="bg-tool-keyboard/10 ring-1 ring-tool-keyboard/25" label="Confirmed this session" />
        <Legend swatchClass="bg-ink/[0.035] ring-1 ring-ink/[0.05]" label="Not tested yet" />
        <span className="ml-auto text-ink-muted">
          {activeKeys.size === 0 ? 'No keys held' : `Holding: ${Array.from(activeKeys).join(' + ')}`}
        </span>
      </div>

      <div className="flex flex-1 items-center justify-center">
        <KeyboardVisual activeKeys={activeKeys} testedKeys={testedKeys} />
      </div>
    </div>
  )
}

function Legend({ swatchClass, label }: { swatchClass: string; label: string }) {
  return (
    <span className="flex items-center gap-2 text-ink-muted">
      <span className={`h-3 w-3 rounded-full ${swatchClass}`} />
      {label}
    </span>
  )
}
