import type { ComponentType } from 'react'
import { accentClasses } from '../../lib/accent'
import type { ToolAccent } from '../../routes'

interface PageHeaderProps {
  icon: ComponentType<{ size?: number; className?: string }>
  title: string
  description: string
  accent: ToolAccent
}

export function PageHeader({ icon: Icon, title, description, accent }: PageHeaderProps) {
  const accentCls = accentClasses[accent]
  return (
    <div className="flex items-start gap-4">
      <div
        className={`flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl ${accentCls.bgSoft} ${accentCls.text}`}
      >
        <Icon size={22} />
      </div>
      <div>
        <h1 className="text-2xl font-semibold text-ink">{title}</h1>
        <p className="mt-1 text-sm text-ink-muted">{description}</p>
      </div>
    </div>
  )
}
