import type { ComponentType, ReactNode } from 'react'
import { Activity, Keyboard, Monitor, MousePointerClick, Zap } from 'lucide-react'
import { ReactionTimerPage } from './features/reaction-timer/ReactionTimerPage'
import { KeyboardTesterPage } from './features/keyboard-tester/KeyboardTesterPage'
import { ClickSpeedPage } from './features/click-tester/ClickSpeedPage'
import { PollingRatePage } from './features/polling-rate/PollingRatePage'
import { RefreshRatePage } from './features/refresh-rate/RefreshRatePage'

export type ToolAccent = 'timer' | 'keyboard' | 'click' | 'polling' | 'refresh'

export interface RouteDef {
  path: string
  label: string
  shortLabel: string
  description: string
  icon: ComponentType<{ size?: number; className?: string }>
  accent: ToolAccent
  element: ReactNode
  isNew?: boolean
}

export const routes: RouteDef[] = [
  {
    path: '/reaction-timer',
    label: 'Reaction Timer',
    shortLabel: 'Reaction',
    description: 'Measure how fast you react to a visual cue.',
    icon: Zap,
    accent: 'timer',
    element: <ReactionTimerPage />,
  },
  {
    path: '/keyboard-tester',
    label: 'Keyboard Tester',
    shortLabel: 'Keyboard',
    description: 'Press any key to confirm it registers correctly.',
    icon: Keyboard,
    accent: 'keyboard',
    element: <KeyboardTesterPage />,
  },
  {
    path: '/click-speed',
    label: 'Click Speed',
    shortLabel: 'Click',
    description: 'Clicks per second and double-click interval.',
    icon: MousePointerClick,
    accent: 'click',
    element: <ClickSpeedPage />,
    isNew: true,
  },
  {
    path: '/polling-rate',
    label: 'Polling Rate',
    shortLabel: 'Polling',
    description: "Estimate your mouse's report rate in Hz.",
    icon: Activity,
    accent: 'polling',
    element: <PollingRatePage />,
    isNew: true,
  },
  {
    path: '/refresh-rate',
    label: 'Refresh Rate',
    shortLabel: 'Refresh',
    description: "Estimate your display's refresh rate in Hz.",
    icon: Monitor,
    accent: 'refresh',
    element: <RefreshRatePage />,
    isNew: true,
  },
]

export const defaultRoute = routes[0].path
