import { useState } from 'react'
import { Trash2, X } from 'lucide-react'
import type { HistoryEntry } from '../../types'
import type { ToolAccent } from '../../routes'
import { accentClasses } from '../../lib/accent'
import { GlassPanel } from '../ui/card'
import { Button } from '../ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle, DialogTrigger } from '../ui/dialog'

interface HistoryPanelProps {
  history: HistoryEntry[]
  onClear: () => void
  onDelete: (id: string) => void
  formatValue: (value: number) => string
  accent: ToolAccent
  unitLabel: string
  emptyLabel?: string
}

export function HistoryPanel({
  history,
  onClear,
  onDelete,
  formatValue,
  accent,
  unitLabel,
  emptyLabel = 'No results yet.',
}: HistoryPanelProps) {
  const [confirmOpen, setConfirmOpen] = useState(false)
  const sorted = [...history].sort((a, b) => b.date - a.date)
  const accentCls = accentClasses[accent]

  return (
    <GlassPanel elevation="standard" className="flex h-full min-h-0 flex-col p-5">
      <div className="mb-4 flex shrink-0 items-center justify-between">
        <h3 className="text-lg font-semibold">History</h3>
        <span className="text-xs text-ink-muted">
          {history.length} {unitLabel}
        </span>
      </div>

      <div className="custom-scrollbar -mr-2 flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto pr-2">
        {sorted.length === 0 ? (
          <p className="mt-10 text-center text-sm text-ink-muted">{emptyLabel}</p>
        ) : (
          sorted.map((entry) => (
            <div
              key={entry.id}
              className="flex shrink-0 items-center justify-between rounded-xl bg-ink/[0.04] px-4 py-3"
            >
              <div>
                <div className={`text-[15px] font-semibold ${accentCls.text}`}>{formatValue(entry.value)}</div>
                <div className="text-xs text-ink-muted">{new Date(entry.date).toLocaleTimeString()}</div>
              </div>
              <button
                onClick={() => onDelete(entry.id)}
                className="rounded-full p-1.5 text-ink-subtle transition-colors hover:bg-ink/[0.06] hover:text-danger"
                title="Delete entry"
              >
                <X size={14} />
              </button>
            </div>
          ))
        )}
      </div>

      <Dialog open={confirmOpen} onOpenChange={setConfirmOpen}>
        <DialogTrigger asChild>
          <Button variant="destructive" size="sm" className="mt-4 w-full shrink-0" disabled={history.length === 0}>
            <Trash2 size={14} /> Clear History
          </Button>
        </DialogTrigger>
        <DialogContent>
          <DialogTitle>Clear history?</DialogTitle>
          <DialogDescription className="mt-2">
            This will permanently delete {history.length} recorded {unitLabel}. This can&apos;t be undone.
          </DialogDescription>
          <div className="mt-6 flex justify-end gap-2">
            <Button variant="ghost" onClick={() => setConfirmOpen(false)}>
              Cancel
            </Button>
            <Button
              variant="destructive"
              onClick={() => {
                onClear()
                setConfirmOpen(false)
              }}
            >
              Clear
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </GlassPanel>
  )
}
