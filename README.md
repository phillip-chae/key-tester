# Key Tester

A small suite of browser-based tools for checking your input hardware and display — built with React, TypeScript, and Vite, styled in a refined "Liquid Glass" aesthetic (layered frosted-glass panels, specular highlights, adaptive shadows, spring-based motion) with full light/dark/system theming.

## Tools

1. **Reaction Timer** — measure how fast you react to a visual cue, with mouse/Spacebar/any-key trigger modes and a run history.
2. **Keyboard Tester** — a full Tenkeyless (TKL) layout that highlights every key as it's pressed, and remembers which keys have been confirmed working this session.
3. **Click Speed** — clicks-per-second over a 5 or 10 second run, plus the interval between your last two clicks.
4. **Polling Rate** — estimates your mouse's report rate (Hz) from mouse-move event timing.
5. **Refresh Rate** — estimates your display's refresh rate (Hz) from animation-frame timing, snapped to the nearest common rate.

Every tool keeps its own run history in `localStorage`, with a confirmation step before clearing it.

> Polling Rate and Refresh Rate are browser-based *estimates*. Browsers throttle and coalesce input/frame events, so a high-end gaming mouse or monitor can read lower than its true spec — treat the numbers as directionally useful (e.g. comparing before/after a settings change), not a certified measurement.

---

## Getting Started

### Prerequisites

[Node.js](https://nodejs.org/) v22.12+ (required by Electron; Docker and CI both build on this version too).

### Installation

```bash
cd key-tester
npm install
```

### Development

```bash
npm run dev
```

Open the URL printed in the terminal (typically [http://localhost:5173](http://localhost:5173)).

### Production build

```bash
npm run build
npm run preview   # preview the dist/ output locally
```

`npm run build` type-checks the project and outputs static files to `dist/`. Routing uses `react-router-dom`'s `HashRouter` (URLs look like `/#/reaction-timer`), chosen deliberately so the same `dist/` output works dropped on any static host *and* loaded straight from disk inside the Electron build below — no server-side rewrite rules needed either way.

### Desktop app (Electron)

Key Tester also ships as an installable desktop app, wrapping the exact same `dist/` build in an Electron shell (see [electron/main.cjs](electron/main.cjs)).

```bash
npm run electron:dev     # vite dev server + Electron together, with live reload
npm run electron:build   # production build, then packages an installer for the current OS
```

`electron:build` outputs to `release/` (gitignored): a `.dmg`/`.zip` on macOS, an NSIS installer on Windows, an `AppImage` on Linux. It builds for whichever OS you run it on by default; cross-building for another platform needs that platform's packaging tools (and, for macOS, generally has to run on a Mac). The build is unsigned. On Intel Macs this usually just means a Gatekeeper warning on first launch (right-click → Open); on Apple Silicon, Gatekeeper is stricter and may instead report the app as "damaged" instead — if so, run `xattr -cr /Applications/Key\ Tester.app` (or wherever you installed it) to clear the quarantine flag, then launch normally. Add your own code-signing identity in `package.json`'s `build` field to avoid this entirely.

### Docker

Key Tester can also be self-hosted as a container — this runs the browser WebUI (not the Electron desktop shell, which is a native GUI app and can't run headless in a container):

```bash
docker compose up -d
```

Open [http://localhost:8080](http://localhost:8080). The image is a two-stage build (Node builds `dist/`, nginx serves it), so it works the same way on any OS that runs Docker.

---

## Tech stack

- **React 19 + TypeScript + Vite**
- **Tailwind CSS v4** for styling, with a small custom `@theme` token set (colors, elevation, per-tool accents) so the CSS variables driving dark mode stay the single source of truth
- **Radix UI primitives** (dialog, popover, switch, tooltip) — accessible, unstyled behavior, styled by hand to match the glass aesthetic instead of a prebuilt component theme
- **react-router-dom** for real per-tool URL routes
- **motion** (the `framer-motion` successor) for page transitions, spring-based state changes, and the sliding nav/segmented-control indicators
- **lucide-react** for icons
- **Electron + electron-builder** for the optional desktop build

## Architecture

```
src/
  routes.tsx              # single source of truth: path, label, icon, accent per tool
  lib/                     # cn() helper, useLocalStorage, ThemeProvider/useTheme
  components/
    ui/                    # design-system primitives (button, card, dialog, popover, switch, tooltip, segmented-control, badge)
    layout/                # AppShell, sidebar/bottom nav, theme toggle
    shared/                # PageHeader, HistoryPanel — reused across all 5 tools
  features/
    reaction-timer/
    keyboard-tester/
    click-tester/
    polling-rate/
    refresh-rate/
```

Each feature folder owns its page component, any feature-specific UI, and a hook containing its logic/state machine (e.g. `useReactionTimer`, `usePollingRate`), independent of styling concerns.

## Releasing

1. Bump the version and tag it:

   ```bash
   npm version patch   # or: minor / major
   git push --follow-tags
   ```

2. Pushing the `vX.Y.Z` tag triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which builds the Windows (amd64) and macOS (arm64) Electron installers and attaches them to a new GitHub Release for that tag. The macOS build is unsigned, same as a local `electron:build` — expect the usual Gatekeeper warning on first launch, or on Apple Silicon a "damaged app" message (see the Desktop app section above for the `xattr -cr` fix).

Enjoy testing your setup!
