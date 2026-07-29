import * as React from 'react'
import { cn } from '../../lib/cn'

type Elevation = 'subtle' | 'standard' | 'heavy'

export interface GlassPanelProps extends React.HTMLAttributes<HTMLDivElement> {
  elevation?: Elevation
}

const elevationClass: Record<Elevation, string> = {
  subtle: 'glass-subtle',
  standard: 'glass',
  heavy: 'glass-heavy',
}

export const GlassPanel = React.forwardRef<HTMLDivElement, GlassPanelProps>(
  ({ className, elevation = 'standard', ...props }, ref) => (
    <div ref={ref} className={cn(elevationClass[elevation], className)} {...props} />
  ),
)
GlassPanel.displayName = 'GlassPanel'
