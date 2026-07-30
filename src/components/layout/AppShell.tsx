import { Outlet, useLocation } from 'react-router-dom'
import { AnimatePresence, motion } from 'motion/react'
import { PanelLeft } from 'lucide-react'
import { SidebarNav } from './NavRail'
import { ThemeToggle } from './ThemeToggle'
import { useSidebar } from './useSidebar'
import { Button } from '../ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '../ui/tooltip'

const SIDEBAR_WIDTH = 256
const SPRING = { type: 'spring', stiffness: 320, damping: 34 } as const

export function AppShell() {
  const location = useLocation()
  const { isOpen, toggle, close } = useSidebar()

  return (
    <div className="mx-auto flex min-h-screen w-full max-w-7xl gap-4 p-4 md:gap-6 md:p-6">
      {/* Backdrop — mobile overlay only, dismisses the sidebar on click */}
      <AnimatePresence>
        {isOpen && (
          <motion.div
            key="sidebar-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={close}
            className="fixed inset-0 z-40 bg-black/40 backdrop-blur-sm md:hidden"
          />
        )}
      </AnimatePresence>

      {/* Mobile sidebar: fixed overlay that slides in over the content, never resizes it */}
      <motion.aside
        initial={false}
        animate={{ x: isOpen ? 0 : '-110%' }}
        transition={SPRING}
        className="glass fixed inset-y-4 left-4 z-50 flex w-72 flex-col p-4 md:hidden"
      >
        <div className="mb-6 px-2 text-xl font-bold tracking-tight text-ink">Key Tester</div>
        <SidebarNav onNavigate={close} />
      </motion.aside>

      {/* Desktop sidebar: part of the layout, collapses to zero width instead of an
          in-between "icon-only" tier — so its width never jumps as the window is
          resized, only when the user explicitly toggles it. */}
      <motion.div
        initial={false}
        animate={{ width: isOpen ? SIDEBAR_WIDTH : 0 }}
        transition={SPRING}
        className="sticky top-6 hidden shrink-0 self-start overflow-hidden md:block"
      >
        <aside className="glass flex w-64 flex-col p-4">
          <div className="mb-6 px-2 text-xl font-bold tracking-tight text-ink">Key Tester</div>
          <SidebarNav />
        </aside>
      </motion.div>

      <div className="flex min-w-0 flex-1 flex-col gap-4">
        <div className="flex items-center gap-3">
          <Tooltip>
            <TooltipTrigger asChild>
              <Button variant="secondary" size="icon" onClick={toggle} aria-label="Toggle sidebar">
                <PanelLeft size={17} />
              </Button>
            </TooltipTrigger>
            <TooltipContent side="bottom">Toggle sidebar</TooltipContent>
          </Tooltip>
          {!isOpen && <span className="text-lg font-bold tracking-tight text-ink">Key Tester</span>}
          <div className="flex-1" />
          <ThemeToggle />
        </div>

        <AnimatePresence mode="wait">
          <motion.main
            key={location.pathname}
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={{ duration: 0.22, ease: [0.25, 0.8, 0.25, 1] }}
            className="flex flex-1 flex-col"
          >
            <Outlet />
          </motion.main>
        </AnimatePresence>
      </div>
    </div>
  )
}
