import type { ToolAccent } from '../routes'

interface AccentClasses {
  text: string
  bg: string
  bgSoft: string
  bgSoftHover: string
  ring: string
}

export const accentClasses: Record<ToolAccent, AccentClasses> = {
  timer: {
    text: 'text-tool-timer',
    bg: 'bg-tool-timer',
    bgSoft: 'bg-tool-timer/10',
    bgSoftHover: 'hover:bg-tool-timer/15',
    ring: 'ring-tool-timer/40',
  },
  keyboard: {
    text: 'text-tool-keyboard',
    bg: 'bg-tool-keyboard',
    bgSoft: 'bg-tool-keyboard/10',
    bgSoftHover: 'hover:bg-tool-keyboard/15',
    ring: 'ring-tool-keyboard/40',
  },
  click: {
    text: 'text-tool-click',
    bg: 'bg-tool-click',
    bgSoft: 'bg-tool-click/10',
    bgSoftHover: 'hover:bg-tool-click/15',
    ring: 'ring-tool-click/40',
  },
  polling: {
    text: 'text-tool-polling',
    bg: 'bg-tool-polling',
    bgSoft: 'bg-tool-polling/10',
    bgSoftHover: 'hover:bg-tool-polling/15',
    ring: 'ring-tool-polling/40',
  },
  refresh: {
    text: 'text-tool-refresh',
    bg: 'bg-tool-refresh',
    bgSoft: 'bg-tool-refresh/10',
    bgSoftHover: 'hover:bg-tool-refresh/15',
    ring: 'ring-tool-refresh/40',
  },
}
