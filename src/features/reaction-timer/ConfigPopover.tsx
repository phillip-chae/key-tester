import { Settings2 } from 'lucide-react'
import { Popover, PopoverContent, PopoverTrigger } from '../../components/ui/popover'
import { Button } from '../../components/ui/button'
import { cn } from '../../lib/cn'
import type { InputMode } from './useReactionTimer'

interface ConfigPopoverProps {
  inputMode: InputMode
  onChange: (mode: InputMode) => void
  open: boolean
  onOpenChange: (open: boolean) => void
}

const options: { value: InputMode; label: string }[] = [
  { value: 'mouse', label: 'Mouse click only' },
  { value: 'space', label: 'Spacebar only' },
  { value: 'any', label: 'Any key or click' },
]

export function ConfigPopover({ inputMode, onChange, open, onOpenChange }: ConfigPopoverProps) {
  return (
    <Popover open={open} onOpenChange={onOpenChange}>
      <PopoverTrigger asChild>
        <Button variant="secondary">
          <Settings2 size={16} />
          Config
        </Button>
      </PopoverTrigger>
      <PopoverContent>
        <h3 className="text-sm font-semibold text-ink">Trigger input</h3>
        <p className="mt-1 text-xs text-ink-muted">Choose what starts and stops the test.</p>
        <div className="mt-4 flex flex-col gap-2">
          {options.map((option) => (
            <button
              key={option.value}
              onClick={() => onChange(option.value)}
              className={cn(
                'rounded-xl px-3.5 py-2.5 text-left text-sm font-medium transition-colors',
                inputMode === option.value
                  ? 'bg-tool-timer text-white'
                  : 'bg-ink/[0.04] text-ink hover:bg-ink/[0.08]',
              )}
            >
              {option.label}
            </button>
          ))}
        </div>
      </PopoverContent>
    </Popover>
  )
}
