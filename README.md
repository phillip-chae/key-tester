# Key Tester

A small suite of tools for checking your input hardware and display, styled in a refined "Liquid Glass" look (layered frosted-glass panels, specular highlights, soft shadows, spring-based motion) with light, dark and system theming. It runs as a native desktop app (Windows, macOS, Linux) and as a static web app, both written in Rust.

## Tools

1. **Reaction Timer**: measure how fast you react to a visual cue, with mouse, Spacebar or any-key trigger modes and a run history.
2. **Keyboard Tester**: a full Tenkeyless (TKL) layout that highlights every key as it's pressed and remembers which keys have been confirmed working this session.
3. **Click Speed**: clicks per second over a 5 or 10 second run, plus the interval between your last two clicks.
4. **Polling Rate**: estimates your mouse's report rate (Hz) from mouse-move event timing.
5. **Refresh Rate**: estimates your display's refresh rate (Hz) from frame timing, snapped to the nearest common rate.

Every tool keeps its own run history, with a confirmation step before clearing it.

> Polling Rate and Refresh Rate are *estimates*. The desktop app timestamps each mouse event as the operating system delivers it, so it can read high polling rates (it reported 125/500/1001 Hz for synthetic 125/500/1000 Hz input in testing). Browsers align mouse-move events to animation frames, so the web version reads close to your display's refresh rate for any fast mouse. Treat the numbers as directionally useful (for example, comparing before and after a settings change), not as a certified measurement.

---

## Desktop app

### Install

Download an installer from the [Releases](../../releases) page: an NSIS installer (`.exe`) for Windows, a `.dmg` for macOS (Apple Silicon and Intel), and a `.deb` or `.AppImage` for Linux.

The builds are unsigned. On Windows, SmartScreen may ask you to confirm the first launch. On macOS, Gatekeeper will warn on first launch (right-click the app → Open); on Apple Silicon it may instead say the app is "damaged". If so, run `xattr -cr "/Applications/Key Tester.app"` once, then open it normally.

On Linux the app needs X11 or Wayland, `libxkbcommon` (with `libxkbcommon-x11` on X11) and a Vulkan or OpenGL (EGL) driver; the `.deb` declares these.

### Your data

Results, theme and sidebar state are saved to `state.json` in:

| OS | Folder |
| --- | --- |
| Windows | `%APPDATA%\Key Tester` |
| macOS | `~/Library/Application Support/Key Tester` |
| Linux | `~/.config/Key Tester` (or `$XDG_CONFIG_HOME/Key Tester`) |

This is the same folder the earlier Electron version of Key Tester used. On first launch, if there is no `state.json` yet, the app imports that version's saved results and settings (read-only: the Electron files are left untouched). Saves are atomic, the previous file is kept as `state.json.bak`, and a file that can't be read is set aside rather than overwritten. See [MIGRATION.md](MIGRATION.md#data-compatibility) for details.

### Command line

```text
key-tester [--data-dir <DIR>] [--page <PAGE>] [--no-import]
```

`--page` opens a tool directly (`reaction-timer`, `keyboard-tester`, `click-speed`, `polling-rate`, `refresh-rate`). `--data-dir` (or `KEY_TESTER_DATA_DIR`) keeps data somewhere else. `RUST_LOG=debug` turns on logging.

### Keyboard shortcuts

Toggle full screen: F11 (Ctrl+Cmd+F on macOS). Minimize: Ctrl/Cmd+M. Close the window: Ctrl/Cmd+W. Quit: Ctrl+Q / Cmd+Q (not on Windows). Zoom in, out and reset: Ctrl/Cmd and `+`, `-`, `0`. On the Keyboard Tester page every key is captured, so these shortcuts are tested rather than acted on.

---

## Building from source

You need [Rust](https://rustup.rs/) 1.95 or newer.

```bash
cargo run --release            # build and start the desktop app
cargo test --workspace         # unit and integration tests
```

On Linux, building needs no system libraries (they are loaded at run time).

### Web version

The web version is a static site: `index.html`, a small JavaScript loader and a WebAssembly module.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # must match Cargo.lock
scripts/build-web.sh             # outputs dist/web
python3 -m http.server -d dist/web 8000
```

Routing uses URL hashes (`/#/reaction-timer`), so `dist/web` works on any static host with no rewrite rules. Results are kept in the browser's `localStorage` with the same keys and formats as the original React version, so existing history carries over.

### Docker

The container serves the web version (not the desktop app, which is a native GUI):

```bash
docker compose up -d
```

Open [http://localhost:8080](http://localhost:8080). The image is a two-stage build (Rust builds `dist/web`, nginx serves it with gzip and a strict Content-Security-Policy; see [packaging/web/nginx.conf](packaging/web/nginx.conf)).

### Packaging installers

```bash
cargo install cargo-packager --version 0.11.8 --locked
cargo packager -p key-tester --release                 # default formats for this OS
cargo packager -p key-tester --release --formats deb   # or nsis, app, dmg, appimage
```

Packages are written to `target/packager/`. The configuration is in [crates/key-tester-desktop/Cargo.toml](crates/key-tester-desktop/Cargo.toml) under `[package.metadata.packager]`, with icons in [packaging/icons](packaging/icons).

### Code signing

Releases are unsigned, as the Electron releases were. To sign:

- **macOS**: set `signing-identity` under `[package.metadata.packager.macos]` to a Developer ID certificate. In CI, cargo-packager imports the certificate from `APPLE_CERTIFICATE` (base64 `.p12`) and `APPLE_CERTIFICATE_PASSWORD`, and notarizes when `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID` (or an App Store Connect API key) are set.
- **Windows**: set `certificate-thumbprint` (or a `sign-command`, for example for Azure Trusted Signing) under `[package.metadata.packager.windows]`.

Keep certificates and passwords in CI secrets, never in the repository.

---

## Tests

| Command | What it covers |
| --- | --- |
| `cargo test --workspace` | Domain logic (characterized against the original TypeScript, including JavaScript number formatting checked against Node.js output), storage format compatibility, state file safety, Electron import from a real Chromium profile, input mapping, the render-thread queue |
| `python3 -m unittest tests/e2e/desktop.py` | The release binary under Xvfb (Linux): Electron data import, polling rate from an exact 500 Hz synthetic mouse, key highlighting |
| `node --test tests/e2e/web.test.mjs` | The web build in Chromium: original `localStorage` formats, a full reaction run, theme, routing, key capture, no CSP violations (`npm install --prefix tests/e2e` first) |

CI runs all of these, plus `cargo fmt`, `cargo clippy` (native and wasm), a minimum-Rust-version check and the Docker build ([.github/workflows/ci.yml](.github/workflows/ci.yml)).

## Architecture

```
crates/
  key-tester-core/      domain logic: the five tests' state machines, history, persisted state formats
  key-tester-ui/        the egui interface shared by desktop and web: design system, shell, pages
  key-tester-desktop/   native app (binary `key-tester`): winit window, wgpu rendering on its own
                        thread, per-event input timestamps, state.json storage, Electron import
  key-tester-web/       WebAssembly app: browser event listeners, localStorage, hash routing
packaging/              icons and the nginx configuration
scripts/build-web.sh    builds dist/web
tests/e2e/              end-to-end tests
```

[MIGRATION.md](MIGRATION.md) explains the design decisions, what changed from the Electron/React version and why, and the measurements behind the performance claims.

## Releasing

1. Bump `version` in the root `Cargo.toml`, commit, then tag and push:

   ```bash
   git tag v0.2.0
   git push origin v0.2.0
   ```

2. The `v*.*.*` tag triggers [.github/workflows/release.yml](.github/workflows/release.yml), which tests and packages the app for Windows (NSIS), macOS (Apple Silicon and Intel DMGs) and Linux (`.deb`, AppImage), plus a tarball of the web version, and attaches them to a GitHub Release for the tag.
