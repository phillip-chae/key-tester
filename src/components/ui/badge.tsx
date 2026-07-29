import * as React from 'react'
import { cn } from '../../lib/cn'

export interface BadgeProps extends React.HTMLAttributes<HTMLSpanElement> {
  tone?: 'neutral' | 'accent'
}

export const Badge: React.FC<BadgeProps> = ({ className, tone = 'neutral', ...props }) => (
  <span
    className={cn(
      'inline-flex items-center rounded-full px-2.5 py-1 text-[11px] font-semibold uppercase tracking-wide',
      tone === 'neutral' ? 'bg-ink/[0.06] text-ink-muted' : 'bg-current/10',
      className,
    )}
    {...props}
  />
)
