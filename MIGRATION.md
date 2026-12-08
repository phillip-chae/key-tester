# Electron/React to Rust migration

This document records the rewrite of Key Tester from Electron + React + TypeScript to Rust, for both the desktop app and the web app. It covers what the original did, the design decisions and their reasons, what changed and why, how user data carries over, how the result was verified, and what was measured.

Contents:

1. [Inventory of the original](#1-inventory-of-the-original)
2. [Architecture decision record](#2-architecture-decision-record)
3. [Feature mapping](#3-feature-mapping)
4. [Dependencies](#4-dependencies)
5. [Data compatibility](#data-compatibility)
6. [Verification](#6-verification)
7. [Performance](#7-performance)
8. [Build and distribution](#8-build-and-distribution)
9. [Known differences and limitations](#9-known-differences-and-limitations)
10. [Remaining non-Rust components](#10-remaining-non-rust-components)

---

## 1. Inventory of the original

The original is still in Git history (the last commit containing it is the parent of the commit that removes it on this branch).

| Area | Original | Notes |
| --- | --- | --- |
| Renderer | React 19, TypeScript, Vite 7, Tailwind CSS v4, Radix (dialog, popover, switch, tooltip), `motion`, `lucide-react`, `react-router-dom` `HashRouter` | One page per tool under `src/features/*`, each with a hook holding its state machine |
| Desktop shell | Electron 43 (`electron/main.cjs`): one `BrowserWindow` 1280×860, minimum 860×600, title "Key Tester", background by OS theme, `contextIsolation`, `sandbox`, no node integration, empty preload, no IPC, Electron's default menu. Dev mode loads the Vite server and opens DevTools; packaged mode loads `dist/index.html` from disk | macOS keeps the app alive when the window closes (standard Electron template) |
| Packaging | electron-builder: appId `com.keytester.desktop`, productName "Key Tester", NSIS (Windows), DMG + ZIP (macOS), AppImage (Linux, configured but not built in CI), no icon, unsigned | `release.yml` built Windows and macOS on `v*.*.*` tags |
| Web | Same `dist/` served by nginx in Docker (`node:22-alpine` build stage) | `docker-compose.yml` maps 8080:80 |
| Persistence | `localStorage` only: `keytester-theme` (`light`/`dark`/`system`), `keytester.sidebarOpen` (`"true"`/`"false"`), `keytester.<tool>.history` (JSON arrays of `{id, value, date}`) for reaction timer, click speed, polling rate and refresh rate | Packaged Electron keeps it in `<userData>/Local Storage/leveldb` under the `file://` origin |
| Input | `window` `keydown`/`keyup` with `preventDefault` (keyboard page, reaction triggers), React `onMouseMove` + `performance.now()` (polling), `onClick` (pads), `requestAnimationFrame` (refresh, timers), `matchMedia` change listener (system theme) | |
| Tests, lint | ESLint only; no automated tests | |

Tool behaviour (all reproduced, see section 3): reaction timer with 2–5 s random delay, early-click detection and three trigger modes; keyboard tester with a TKL layout, held and "confirmed this session" states and reset; click speed with 5/10 s runs, CPS to one decimal and the last interval; polling rate over 3 s ignoring gaps over 100 ms; refresh rate over 2 s of frames with outlier trimming and snapping to common rates; per-tool history panels with delete and a confirmed "Clear History"; collapsible sidebar (bottom nav on narrow windows); light/dark/system theme; hash routes with a redirect for unknown paths.

## 2. Architecture decision record

**Status:** accepted. **Context:** the requirement is a full Rust rewrite of every stack (desktop and web), keeping behaviour, look and user data, with lower overhead.

### Decision

A Cargo workspace with one UI written once and two thin hosts:

```
key-tester-core     pure domain logic: the tools' state machines, history, persisted formats. No UI, no I/O.
key-tester-ui       egui interface for both hosts: design system, app shell, the five pages.
key-tester-desktop  native host: winit + egui-wgpu, render thread, file storage, Electron import.
key-tester-web      wasm32 host: eframe WebRunner (WebGL via glow), DOM listeners, localStorage.
```

### Options considered

| Option | Verdict |
| --- | --- |
| **Tauri** (Rust shell, keep React) | Rejected: the requirement is a Rust rewrite of every stack, and the UI would stay TypeScript. |
| **Dioxus / Leptos** (Rust, HTML/CSS rendering) | Rejected for desktop: they render through a system WebView (still a browser engine per window), and they would not remove the browser's input coalescing that limits the polling test. |
| **Slint / iced** (native retained-mode GUIs) | Viable, but the design relies on custom-drawn glass panels, shadows, spring animations and a pixel-matched keyboard; both would need most of it drawn by hand anyway, and neither targets the browser as directly as egui/eframe. |
| **egui + wgpu (desktop) / eframe (web)** | **Chosen.** Immediate-mode drawing makes custom visuals straightforward, one code base renders identically on desktop and web, and on desktop it gives direct access to OS input events and their arrival times. |

### Consequences and key design points

- **Input timing is part of the domain.** Every keyboard and pointer event carries a `Timestamp` taken the moment it arrives (desktop: at the top of the winit callback on the main thread; web: `performance.now()` in the event listener, as the original handlers did). The core state machines never read a clock themselves, which makes them deterministic and testable.
- **Rendering cannot delay input.** On desktop, the window and event loop stay on the main thread, which only timestamps, translates and queues events. A dedicated render thread owns the app, runs egui, persists state and presents frames (`AutoVsync`, at most one frame queued). The window is shown only after its first frame, so there is no blank flash.
- **Events reach the app before egui.** `KeyTesterApp::handle_input` sees every event first and decides whether egui should also get it (`Routing::Consumed` reproduces the original's `preventDefault`), so the keyboard page captures shortcuts exactly as the original did.
- **Pixel fidelity was a goal, not an approximation.** Inter and Lucide are bundled (subset) so text and icons match; CSS box shadows are reproduced analytically (Gaussian rounded-box integral), and Tailwind spacing, radii and colours are carried over as constants. Section 6 shows the screenshot comparison.
- **Unsafe code is forbidden** (`unsafe_code = "deny"` workspace-wide); errors are `Result`s; clippy `pedantic` runs with warnings denied in CI.

## 3. Feature mapping

| Original | Rust |
| --- | --- |
| `routes.tsx` (paths, labels, icons, accents) | `core::tool::Tool` (`ALL`, `path`, `from_path`), `ui::theme` accents |
| `useReactionTimer`, `TimerDisplay`, `ConfigPopover` | `core::reaction`, `ui::pages::reaction` (popover in `ui::widgets::overlay`) |
| `useKeyTracking`, `KeyboardVisual` | `core::keyboard` (layout, held order, tested set), `ui::pages::keyboard`; desktop `keymap.rs` maps physical keys to the same DOM `code` names |
| `useClickTracking` | `core::click_speed`, `ui::pages::click_speed` |
| `usePollingRate` | `core::polling` (adds a jitter-proof peak for native timing, section 9) |
| `useRefreshRate` | `core::refresh`, `ui::pages::refresh` |
| `HistoryPanel`, `useLocalStorage` | `core::history`, `core::persist`, `ui::pages::mod` (history panel, confirm dialog) |
| `AppShell`, `NavRail`, `useSidebar` | `ui::shell`, `ui::app` (sidebar, bottom nav under 768 px) |
| `ThemeToggle`, `lib/theme.tsx` | `core::theme`, `ui::widgets::segmented`; desktop `system_theme.rs` (winit theme, XDG portal on Linux), web `matchMedia` listener |
| `ui/*` (button, card, badge, dialog, popover, switch, tooltip, segmented control) | `ui::widgets::*` |
| `motion` springs and transitions | `ui::anim` (spring solver and CSS cubic-bezier, tested against reference values) |
| `toLocaleTimeString()` | `ui::timefmt` (12/24-hour from the locale; desktop reads the OS locale, web asks `Intl.DateTimeFormat`) |
| `HashRouter` | web: hash ↔ route sync (`history.replaceState` for redirects); desktop: `--page` |
| `electron/main.cjs` window options | `desktop/main.rs` (same size, minimum size, title, theme-coloured background) |
| Electron default menu | Keyboard accelerators kept (fullscreen, minimize, close, quit, zoom); the menu bar itself is not drawn (section 9) |
| electron-builder | cargo-packager (`[package.metadata.packager]`) |
| Dockerfile (Node → nginx) | Dockerfile (Rust/wasm-bindgen → nginx) with gzip and CSP |

## 4. Dependencies

**Replaced** (all npm runtime and build dependencies): React, React DOM, react-router-dom, Radix UI, motion, lucide-react (icons now from a subset of the Lucide font), Tailwind CSS, clsx, tailwind-merge, Vite, TypeScript, ESLint, Electron, electron-builder.

**Added (Rust):**

| Crate | Why |
| --- | --- |
| `egui`, `egui-winit`, `egui-wgpu`, `wgpu`, `winit` | Desktop UI, windowing, GPU rendering (Vulkan, Metal, DX12, GL) |
| `eframe` (glow), `wasm-bindgen`, `web-sys`, `js-sys`, `wasm-bindgen-futures` | Web host |
| `serde`, `serde_json` | Persisted formats (byte-compatible with `JSON.stringify`) |
| `chrono` | Local time for history entries |
| `fastrand` | Reaction delay and UUID v4 generation |
| `directories` | Per-OS config folder (same as Electron's `userData`) |
| `rusty-leveldb` | Read-only import of Electron's Local Storage |
| `tempfile` | Copy of the LevelDB directory for import, so the original is never opened for writing |
| `zbus`, `futures-lite` (Linux only) | XDG desktop portal colour-scheme setting and change notifications |
| `sys-locale` | 12/24-hour clock from the OS locale |
| `log`, `env_logger`, `pollster` | Logging; blocking on wgpu setup |

**Removed:** the `preload.cjs` (it exposed nothing), Electron's DevTools and reload menu items (developer features), `concurrently`.

`cargo deny`/`cargo audit` were not run in this environment; CI runs fmt, clippy, tests on three OSes, MSRV, web, Docker and E2E jobs.

## Data compatibility

### Desktop

- **Location:** `state.json` in `<config dir>/Key Tester/`, which is exactly Electron's `userData` for productName "Key Tester" (`%APPDATA%`, `~/Library/Application Support`, `~/.config`). Overridable with `--data-dir` or `KEY_TESTER_DATA_DIR`.
- **Format:** versioned JSON (`schemaVersion: 1`) holding `theme`, `sidebarOpen` and `history.<tool>`, with entries in the original `{id, value, date}` shape and field order.
- **First-run import from Electron:** only when no `state.json` exists. The app looks in `<data dir>/Local Storage/leveldb` and, for the default location only, in `<config>/key-tester/Local Storage/leveldb` (the unpackaged `electron .` folder). It **copies** the LevelDB directory to a temporary folder and opens the copy read-only, so Electron's files are never modified (a test checks they stay byte-identical). Keys are decoded from Chromium's format (origin prefix, Latin-1 or UTF-16LE values), the `file://` origin is preferred, and values go through the same parsing as the web version, so malformed entries are dropped exactly as the original's `useLocalStorage` would ignore them. The imported state is written to `state.json` immediately.
- **Safe writes:** a background thread writes to a temporary file, `fsync`s it, renames it over `state.json` and syncs the directory. The first save of each session copies the previous file to `state.json.bak`.
- **Never destroy data:** a `state.json` that is not valid JSON is renamed to `state.json.corrupt-<ms>` before starting fresh; a file whose entries were partly invalid is copied to `state.json.damaged-<ms>` before the cleaned version is saved; a file with a newer `schemaVersion` is loaded read-only and never overwritten.
- **Migrations:** `schemaVersion` gates future changes; unknown fields in a same-version file are tolerated.

### Web

The web version reads and writes the original `localStorage` keys and value formats, writing only keys whose value changed, so a browser that used the React version keeps its history and settings, and switching back would still work.

## 6. Verification

### Automated tests

| Suite | Count | What it covers |
| --- | --- | --- |
| `key-tester-core` | 55 | Each tool's state machine, characterized from the TypeScript behaviour (timings, rounding, edge cases such as early clicks, keys that only stop, deadline boundaries); JavaScript `Math.round`/`toFixed`/number printing checked against values captured from Node.js; `localStorage` parsing and byte-identical write-back; the desktop document format; history ordering; UUID v4 bits |
| `key-tester-ui` | 13 | Spring and cubic-bezier animation against reference values, time formatting, shadow geometry against a numeric Gaussian blur |
| `key-tester-desktop` | 30 | State file lifecycle (fresh, import, round trip, backup, corrupt, newer schema, damaged entries, coalesced background saves), Electron import including a **real Chromium-written LevelDB profile** (`tests/fixtures`), physical key → DOM code mapping for every layout key, CLI parsing, portal values, the render thread's queue |
| `tests/e2e/desktop.py` | 3 | Release binary under Xvfb with XTest input: Electron import, polling rate from an exact 500 Hz stream, held-key highlight. Also passed against the installed `.deb` |
| `tests/e2e/web.test.mjs` | 1 (13 checks) | Web build in Chromium, served with the production CSP (also run against the Docker image): original storage formats preserved and written, a full reaction run, theme, unknown-route redirect, sidebar navigation, key capture, no CSP violations or console errors |

Commands and results on this branch: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets` and `cargo clippy -p key-tester-web --target wasm32-unknown-unknown --all-targets` with no warnings (pedantic); `cargo test --workspace` all passing; `cargo build --release` succeeds; `cargo +1.95 check --workspace --all-targets` (MSRV) succeeds.

### Differential checks against the original

- **Screenshots.** Twenty states (5 pages, history list, popover, dialog, sidebar closed, keys held; light and dark) were captured from the original (built `dist/` in Chromium at 1280×860) and from the Rust release build at the same size, then compared pixel by pixel. Differences are 0.7–1.7 % of pixels, almost all text antialiasing, except the clear-history dialog (about 5 %), where the original blurs the page behind the backdrop (section 9). This pass found and fixed one real difference (the "Start test" buttons used the wrong variant).
- **Packaged Electron vs Rust, side by side** at 1280×860: identical layout apart from Electron's menu bar.
- **Polling rate with exact synthetic input** (XTest motion at 125, 500 and 1000 Hz, injector timing verified):

| True rate | Electron 43 (packaged) | Rust desktop |
| --- | --- | --- |
| 125 Hz | 60 Hz avg, 72 peak | 125 avg, 132 peak |
| 500 Hz | 60 Hz avg, 70 peak | 500 avg, 524 peak |
| 1000 Hz | 60 Hz avg, 68 peak | 1001 avg, 1059 peak |

  The first Rust run showed peaks of 5800–8000 Hz; the cause (single-gap peaks measure delivery jitter once events are no longer frame-aligned) was fixed in `core::polling` before these numbers were taken.

## 7. Performance

Measured on this branch's CI-like Linux container (4 vCPUs, no GPU: both apps render in software on Xvfb, Rust through Mesa lavapipe, Electron through SwiftShader). Medians of 5 runs; the harness is described below. Absolute numbers on real hardware will differ, the comparison is like for like.

| Metric | Electron 43 (packaged) | Rust | Change |
| --- | --- | --- | --- |
| Launch to fully drawn UI | 0.95 s | 0.20 s | 4.7× faster |
| Launch to first pixels | 0.28 s | 0.20 s | |
| Memory (PSS, all processes) | 314 MiB (6 processes) | 96 MiB (1 process) | −69 % |
| Memory (RSS, summed) | 681 MiB | 143 MiB | −79 % |
| CPU while idle (10 s) | 0.1 % | 0.0 % | |
| Installed size (Linux) | 388 MB (unpacked app dir) | 16.5 MB (single binary) | −96 % |
| Download size (gzip of the above) | 138 MB | 6.9 MB (`.deb`: 7.0 MB) | −95 % |

Rust's memory figure is dominated by the software Vulkan driver (lavapipe and LLVM); with a hardware driver it is expected to be lower, but that was not measured here.

Harness: the app is launched on an empty profile while the screen is grabbed every few milliseconds; "ready" is the first grab within 1 % of the settled UI. Memory is PSS/RSS summed over the process tree 3 s after ready; idle CPU is the tree's user+system time over the following 10 s.

**Web:** the WebAssembly build is larger to download than the React bundle: 3.19 MB wasm (1.20 MB gzipped) plus an 85 KB JavaScript loader (12 KB gzipped), against 504 KB JavaScript (162 KB gzipped) and 31 KB CSS. The Docker image serves precompressed files. `wasm-opt -Oz` (binaryen 132) shrinks the raw wasm by 9 % but makes the gzipped size 2.5 % larger, so it is optional. This is a regression in first-load size for the web version; once cached, it does not affect use.

## 8. Build and distribution

See the README for commands. Summary:

- **Desktop:** `cargo build --release` (thin LTO, one codegen unit, stripped, `panic = "abort"`). Installers with cargo-packager: NSIS on Windows, `.app`/`.dmg` on macOS for Apple Silicon and Intel, `.deb` and AppImage on Linux (`.deb` built and installed in testing; AppImage could not be built in this sandbox because cargo-packager's downloader does not trust the sandbox's proxy certificate, and is left to CI). Icons are rendered from the original `favicon.svg`; the window icon is drawn from the same shapes at run time.
- **Web:** `scripts/build-web.sh` (cargo build for `wasm32-unknown-unknown` → `wasm-bindgen --target web`, optional `wasm-opt`). The script replaces only its own output files and refuses to write into an unrelated non-empty directory.
- **Docker:** `rust:1.97-slim-bookworm` build stage → `nginx:1.29-alpine` with [packaging/web/nginx.conf](packaging/web/nginx.conf) (gzip_static, `Cache-Control: no-cache`, CSP `default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; style-src-attr 'unsafe-inline'` and more). Built and tested here; image size 99.6 MB.
- **CI** (`ci.yml`): fmt; clippy native and wasm with `-D warnings`; tests and release build on Ubuntu, Windows and macOS; MSRV 1.95; web build with the E2E test; desktop E2E under Xvfb; Docker build.
- **Release** (`release.yml`, on `v*.*.*` tags): tests then packages each platform and attaches the installers and a web tarball to the GitHub Release. Builds are unsigned as before; the README describes signing and notarization settings.

## 9. Known differences and limitations

Intentional changes:

- **Polling rate on desktop is no longer capped by the browser.** The desktop app reads the true event rate (section 6), so its numbers are higher than the Electron app's for any mouse above ~60 Hz. The footnote says so. The **peak** uses the fastest 200 ms stretch on desktop instead of `1000 / shortest gap`: with unthrottled OS timestamps a single short gap measures delivery jitter (it read 8 kHz for a 1 kHz mouse). The web version keeps the original formula and wording exactly.
- **No in-window menu bar** on Windows/Linux. Electron's default menu offered quit, close, minimize, full screen, zoom (all kept as the same shortcuts), edit commands (the app has no text fields), and reload/DevTools (developer tools). The content area is 27 px taller as a result.
- **macOS:** closing the window quits the app (Electron's template kept a windowless app running in the Dock, with nothing to do in it).
- **Zoom** works (Ctrl/Cmd +/−/0) but is not remembered between launches.

Unavoidable or not yet done:

- **No backdrop blur.** CSS `backdrop-filter` blurs whatever is behind the glass panels. Over the flat page background this is invisible, but behind the clear-history dialog's backdrop and the reaction config popover the page shows sharp instead of blurred (about 5 % of pixels differ in the dialog state). Doing it properly needs an extra render-to-texture and blur pass in both renderers.
- **Times in history lists** follow the locale's 12/24-hour preference but always use English AM/PM and Western digits, where `toLocaleTimeString` would localize them.
- **Refresh rate on headless/virtual displays:** without vsync (e.g. Xvfb) frames are not paced, so the reading reflects render speed. On real displays the swapchain is vsynced (`AutoVsync`, max one frame queued).
- **Polling rate on macOS** may still be limited by macOS's own mouse-event coalescing; this was not measured (no macOS hardware here).
- **Web download size** is larger than before (section 7).
- **Linux runtime libraries** (`libxkbcommon-x11`, a Vulkan or EGL driver) must be present; minimal containers may lack `libxkbcommon-x11-0`.
- Untested here: Windows and macOS builds run only in CI; installers for those platforms, Wayland sessions and HiDPI scaling were not exercised by hand.

## 10. Remaining non-Rust components

| Component | Why it is not Rust |
| --- | --- |
| `crates/key-tester-web/static/index.html`, `main.js`, `style.css` | A browser needs an HTML page and a script to fetch and start WebAssembly. They only load the module and show an error if that fails. |
| `key_tester_web.js` (generated) | wasm-bindgen's glue between WebAssembly and browser APIs; generated at build time. |
| nginx (Docker image) | A static file server for the web build. Any static host works; nginx kept the original Docker setup. |
| `scripts/build-web.sh` | Build orchestration (cargo, wasm-bindgen, copying files). |
| `tests/e2e/web.test.mjs` (Node, Playwright) | Drives a real browser to test the web build; test tooling only, not shipped. |
| `tests/e2e/desktop.py` (Python) | Drives the desktop binary through X11 (Xvfb, XTest); test tooling only, not shipped. |
| GitHub Actions YAML | CI configuration. |
