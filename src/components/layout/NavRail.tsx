import { NavLink } from 'react-router-dom'
import { motion } from 'motion/react'
import { routes } from '../../routes'
import { accentClasses } from '../../lib/accent'
import { Badge } from '../ui/badge'

export function SidebarNav() {
  return (
    <nav className="flex flex-col gap-1">
      {routes.map((route) => {
        const Icon = route.icon
        const accent = accentClasses[route.accent]
        return (
          <NavLink
            key={route.path}
            to={route.path}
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
                <span className={`flex-1 ${isActive ? 'text-ink' : ''}`}>{route.label}</span>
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
  )
}

export function BottomNav() {
  return (
    <nav className="glass flex items-center justify-around px-2 py-2">
      {routes.map((route) => {
        const Icon = route.icon
        const accent = accentClasses[route.accent]
        return (
          <NavLink
            key={route.path}
            to={route.path}
            className="relative flex flex-1 flex-col items-center gap-0.5 rounded-2xl px-2 py-1.5 text-[10px] font-medium text-ink-muted transition-colors"
          >
            {({ isActive }) => (
              <>
                {isActive && (
                  <motion.span
                    layoutId="nav-active-pill-bottom"
                    className={`absolute inset-0 -z-10 rounded-2xl ${accent.bgSoft}`}
                    transition={{ type: 'spring', stiffness: 500, damping: 35 }}
                  />
                )}
                <Icon size={19} className={isActive ? accent.text : undefined} />
                <span className={isActive ? accent.text : undefined}>{route.shortLabel}</span>
              </>
            )}
          </NavLink>
        )
      })}
    </nav>
  )
}
