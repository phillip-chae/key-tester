import { Monitor, Moon, Sun } from 'lucide-react'
import { SegmentedControl } from '../ui/segmented-control'
import { useTheme } from '../../lib/theme'

export function ThemeToggle() {
  const { preference, setPreference } = useTheme()

  return (
    <SegmentedControl
      layoutId="theme-toggle-pill"
      value={preference}
      onChange={setPreference}
      iconOnly
      options={[
        { value: 'light', label: 'Light theme', icon: <Sun size={15} /> },
        { value: 'dark', label: 'Dark theme', icon: <Moon size={15} /> },
        { value: 'system', label: 'Match system', icon: <Monitor size={15} /> },
      ]}
    />
  )
}
