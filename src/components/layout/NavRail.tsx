import { NavLink } from 'react-router-dom'
import { motion } from 'motion/react'
import { routes } from '../../routes'
import { accentClasses } from '../../lib/accent'
import { cn } from '../../lib/cn'
import { Badge } from '../ui/badge'

interface SidebarNavProps {
  /** Called after a nav link is clicked — used to auto-close the mobile overlay sidebar. */
  onNavigate?: () => void
}

export function SidebarNav({ onNavigate }: SidebarNavProps) {
  return (
    <div className="flex flex-1 flex-col">
      <nav className="flex flex-col gap-1">
        {routes.map((route) => {
          const Icon = route.icon
          const accent = accentClasses[route.accent]

          return (
            <NavLink
              key={route.path}
              to={route.path}
              onClick={onNavigate}
              className="relative flex items-center gap-3 rounded-2xl px-3.5 py-2.5 text-sm font-medium text-ink-muted transition-colors hover:text-ink"
            >
              {({ isActive }) => (
                <>
                  {isActive && (
                    <motion.span
                      layoutId="nav-active-pill"
                      className={`absolute inset-0 -z-10 rounded-2xl ${accent.bgSoft}`}
                      transition={{ type: 'spring', stiffness: 500, damping: 35 }}
                    />
                  )}
                  <Icon size={18} className={isActive ? accent.text : undefined} />
                  <span className={cn('flex-1', isActive && 'text-ink')}>{route.label}</span>
                  {route.isNew && (
                    <Badge tone="accent" className={accent.text}>
                      New
                    </Badge>
                  )}
                </>
              )}
            </NavLink>
          )
        })}
      </nav>
      <div className="mt-auto px-3.5 pt-4 text-xs text-ink-muted">v{__APP_VERSION__}</div>
    </div>
  )
}
