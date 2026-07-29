import { Outlet, useLocation } from 'react-router-dom'
import { AnimatePresence, motion } from 'motion/react'
import { BottomNav, SidebarNav } from './NavRail'
import { ThemeToggle } from './ThemeToggle'

export function AppShell() {
  const location = useLocation()

  return (
    <div className="mx-auto flex min-h-screen w-full max-w-7xl flex-col gap-4 p-4 pb-28 md:flex-row md:gap-6 md:p-6 md:pb-6">
      <aside className="glass sticky top-6 hidden shrink-0 self-start p-4 md:flex md:w-60 md:flex-col">
        <div className="mb-6 px-2 text-xl font-bold tracking-tight text-ink">Key Tester</div>
        <SidebarNav />
        <div className="mt-8 flex justify-center">
          <ThemeToggle />
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col gap-4">
        <div className="flex items-center justify-between md:hidden">
          <span className="text-lg font-bold tracking-tight text-ink">Key Tester</span>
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

      <div className="fixed inset-x-4 bottom-4 z-40 md:hidden">
        <BottomNav />
      </div>
    </div>
  )
}
