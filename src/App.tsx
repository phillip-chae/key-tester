import { HashRouter, Navigate, Route, Routes } from 'react-router-dom'
import { ThemeProvider } from './lib/theme'
import { TooltipProvider } from './components/ui/tooltip'
import { AppShell } from './components/layout/AppShell'
import { routes, defaultRoute } from './routes'

function App() {
  return (
    <ThemeProvider>
      <TooltipProvider delayDuration={200}>
        <HashRouter>
          <Routes>
            <Route element={<AppShell />}>
              <Route index element={<Navigate to={defaultRoute} replace />} />
              {routes.map((route) => (
                <Route key={route.path} path={route.path.slice(1)} element={route.element} />
              ))}
              <Route path="*" element={<Navigate to={defaultRoute} replace />} />
            </Route>
          </Routes>
        </HashRouter>
      </TooltipProvider>
    </ThemeProvider>
  )
}

export default App
